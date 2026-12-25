//! PDF text extraction with poppler's `pdftotext`, run as a bounded child
//! process because PDFs are untrusted input.

use axon_api::source::*;
use axon_core::logging::log_warn;
use base64::Engine as _;

use super::fetch::header_value;
use crate::adapter::Result;
use crate::cli_tool::{CliToolSource, exec::execute_command};
use crate::web_engine::engine::url_utils::sanitize_url_for_reporting;

const PDFTOTEXT: &str = "pdftotext";
const TIMEOUT_MS: u64 = 30_000;
/// Address space limit. A small hostile PDF can ask for many gigabytes; a
/// 2,400-page packet runs in 64 MiB.
const MAX_MEMORY_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Output cap. A 1,000-page agenda packet is about 3 MB of laid-out text.
const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
/// prlimit's exit code when the program to run does not exist.
const PRLIMIT_NOT_FOUND: i32 = 127;
const MAX_LISTED_PAGES: usize = 20;

/// Whether an origin sent a PDF, by its declared type or its leading bytes.
pub(super) fn is_pdf(fetched: &FetchedResource) -> bool {
    header_value(&fetched.headers, "content-type").is_some_and(|value| is_pdf_type(&value))
        || match &fetched.content {
            ContentRef::InlineText { text } => text.starts_with("%PDF-"),
            // Base64 of the first six bytes, which hold all of "%PDF-".
            ContentRef::InlineBytes { bytes_base64, .. } => bytes_base64.starts_with("JVBERi"),
            ContentRef::Artifact { .. } | ContentRef::External { .. } => false,
        }
}

pub(crate) fn is_pdf_type(content_type: &str) -> bool {
    let mime = content_type.split(';').next().unwrap_or_default();
    mime.trim().eq_ignore_ascii_case("application/pdf")
}

/// Replace fetched PDF bytes with their text, and warn about pages without any.
pub(super) async fn text_content(
    item: &ManifestItem,
    content: &ContentRef,
    warnings: &mut Vec<SourceWarning>,
) -> Result<ContentRef> {
    let bytes = match content {
        ContentRef::InlineText { text } => text.clone().into_bytes(),
        ContentRef::InlineBytes { bytes_base64, .. } => base64::engine::general_purpose::STANDARD
            .decode(bytes_base64)
            .map_err(|error| failure("web.pdf.unreadable", error.to_string()))?,
        ContentRef::Artifact { .. } | ContentRef::External { .. } => Vec::new(),
    };
    let (text, missing_pages) = extract_text(PDFTOTEXT, &bytes, MAX_TEXT_BYTES)
        .await
        .map_err(|error| {
            error
                .with_source_id(item.source_id.0.clone())
                .with_context("uri", sanitize_url_for_reporting(&item.canonical_uri))
        })?;
    if let Some(message) = &missing_pages {
        let report_uri = sanitize_url_for_reporting(&item.canonical_uri);
        log_warn(&format!("web pdf {report_uri}: {message}"));
    }
    warnings.extend(missing_pages.map(|message| SourceWarning {
        code: "web.pdf.pages_without_text".to_string(),
        severity: Severity::Warning,
        message,
        source_item_key: Some(item.source_item_key.clone()),
        retryable: false,
    }));
    Ok(ContentRef::InlineText { text })
}

/// The text, plus a message when some pages have none.
async fn extract_text(
    program: &str,
    bytes: &[u8],
    max_text_bytes: usize,
) -> Result<(String, Option<String>)> {
    let temp_error = |error: std::io::Error| {
        host_failure(
            "web.pdf.extraction_failed",
            format!("could not write a temporary file: {error}"),
        )
    };
    let file = tempfile::NamedTempFile::new().map_err(temp_error)?;
    tokio::fs::write(file.path(), bytes)
        .await
        .map_err(temp_error)?;
    let mut argv = ["-layout", "-enc", "UTF-8"].map(str::to_string).to_vec();
    argv.extend([file.path().to_string_lossy().into_owned(), "-".to_string()]);
    let mut command = program.to_string();
    if cfg!(target_os = "linux") {
        // prlimit replaces itself with the program, so the timeout still kills it.
        let limit = format!("--as={MAX_MEMORY_BYTES}");
        argv.splice(0..0, [limit, "--core=0".to_string(), command]);
        command = "prlimit".to_string();
    }
    let command = CliToolSource {
        command,
        argv,
        env_allowlist: vec!["PATH".to_string()],
        side_effect_class: "read_only".to_string(),
        timeout_ms: TIMEOUT_MS,
        output_cap_bytes: max_text_bytes,
        audit_metadata: Vec::new(),
    };
    let output = execute_command(&command).await.map_err(|error| {
        if error.code == "tool.spawn_failed" {
            extractor_missing(program, &error.message)
        } else {
            host_failure("web.pdf.extraction_failed", error.to_string())
        }
    })?;
    if output.exit_code.is_none() {
        return Err(failure(
            "web.pdf.extraction_failed",
            format!("{program} was stopped; the PDF may need more memory than is allowed"),
        ));
    }
    if output.exit_code != Some(0) {
        if cfg!(target_os = "linux") && output.exit_code == Some(PRLIMIT_NOT_FOUND) {
            return Err(extractor_missing(program, &output.stderr));
        }
        if output.stderr.contains("Incorrect password") {
            return Err(failure("web.pdf.encrypted", "the PDF needs a password"));
        }
        let cause = output.stderr.lines().next().unwrap_or("no error output");
        return Err(failure(
            "web.pdf.unreadable",
            format!("{program} could not read the PDF: {cause}"),
        ));
    }
    // The runner drops output past the cap, so a full buffer means cut text.
    if output.stdout.len() >= max_text_bytes {
        return Err(failure(
            "web.pdf.text_too_large",
            format!("the PDF holds more than {max_text_bytes} bytes of text"),
        ));
    }
    Ok((
        usable_text(&output.stdout)?,
        pages_without_text(&output.stdout),
    ))
}

/// Scanned pages in a mixed PDF hold no text. Blank pages look the same.
fn pages_without_text(raw: &str) -> Option<String> {
    // A form feed ends each page.
    let pages: Vec<_> = raw.split_terminator('\u{c}').collect();
    let empty: Vec<_> = (1..)
        .zip(&pages)
        .filter(|(_, page)| !page.chars().any(char::is_alphanumeric))
        .map(|(number, _)| number.to_string())
        .collect();
    let listed = &empty[..empty.len().min(MAX_LISTED_PAGES)];
    let more = match empty.len() - listed.len() {
        0 => String::new(),
        rest => format!(" and {rest} more"),
    };
    (!empty.is_empty()).then(|| {
        format!(
            "{} of {} pages have no text layer, so their content is missing: page {}{more}",
            empty.len(),
            pages.len(),
            listed.join(", ")
        )
    })
}

/// Reject a PDF without real text, and drop the stray control characters that
/// would make the document stage treat the rest as binary.
fn usable_text(raw: &str) -> Result<String> {
    let undecodable = |c: char| {
        c == char::REPLACEMENT_CHARACTER
            || (c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}'))
    };
    let visible = raw.chars().filter(|c| !c.is_whitespace()).count();
    let garbage = raw.chars().filter(|c| undecodable(*c)).count();
    if !raw.chars().any(char::is_alphanumeric) || garbage * 10 > visible {
        return Err(failure(
            "web.pdf.no_text",
            "the PDF has no readable text layer; it is probably a scan, and OCR is not supported",
        ));
    }
    // A form feed ends each page.
    let text = raw.replace('\u{c}', "\n\n");
    Ok(text.replace(undecodable, ""))
}

fn extractor_missing(program: &str, cause: &str) -> ApiError {
    host_failure(
        "web.pdf.extractor_missing",
        format!(
            "could not start {program}; install poppler-utils (Debian, Ubuntu, Fedora) or poppler (Homebrew): {}",
            cause.trim()
        ),
    )
}

/// A failure of this host, not of the PDF. It is retryable, because a final
/// failure can remove the page's indexed copy.
fn host_failure(code: &str, message: impl Into<String>) -> ApiError {
    let mut error = failure(code, message);
    error.retryable = true;
    error
}

fn failure(code: &str, message: impl Into<String>) -> ApiError {
    ApiError::new(code, ErrorStage::Fetching, message.into())
}

#[cfg(test)]
#[path = "pdf_tests.rs"]
mod tests;
