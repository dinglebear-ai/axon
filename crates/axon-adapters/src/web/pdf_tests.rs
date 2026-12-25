use httpmock::prelude::*;

use super::*;
use crate::adapter::SourceAdapter;
use crate::boundary::RenderProvider;
use crate::providers::chrome_render::{ChromeRenderConfig, ChromeRenderProvider};
use crate::providers::http_fetch::{HttpFetchConfig, HttpFetchProvider};
use crate::web::{WebSourceAdapter, acquire::acquire_changed_items};
use crate::web_tests::web_plan;

const AGENDA: &[u8] = include_bytes!("../../fixtures/web/pdf/agenda.pdf");
const MIXED: &[u8] = include_bytes!("../../fixtures/web/pdf/mixed.pdf");
const SCANNED: &[u8] = include_bytes!("../../fixtures/web/pdf/scanned.pdf");
const ENCRYPTED: &[u8] = include_bytes!("../../fixtures/web/pdf/encrypted.pdf");

/// Tests that run the real program skip on a developer machine without
/// poppler. CI installs `poppler-utils`, so a missing program fails there.
fn pdftotext_missing() -> bool {
    let missing = std::process::Command::new(PDFTOTEXT)
        .arg("-v")
        .output()
        .is_err();
    assert!(
        !(missing && std::env::var_os("CI").is_some()),
        "CI must install poppler-utils"
    );
    if missing {
        eprintln!("skipped: {PDFTOTEXT} is not installed");
    }
    missing
}

async fn extract_code(bytes: &[u8]) -> String {
    extract_text(PDFTOTEXT, bytes, MAX_TEXT_BYTES)
        .await
        .expect_err("PDF must be rejected")
        .code
        .to_string()
}

#[tokio::test]
async fn table_rows_keep_their_columns_and_pages_stay_apart() {
    if pdftotext_missing() {
        return;
    }
    let (text, missing_pages) = extract_text(PDFTOTEXT, AGENDA, MAX_TEXT_BYTES)
        .await
        .expect("agenda text");

    let column = |row: &str, cell: &str| {
        text.lines()
            .find(|line| line.starts_with(row))
            .and_then(|line| line.find(cell))
            .unwrap_or_else(|| panic!("no {cell:?} in row {row:?} of {text}"))
    };
    assert!(text.contains("\n1. Call to order\n2. Bid opening: Road resurfacing\n"));
    assert_eq!(
        column("Contractor", "Base bid"),
        column("Acme Paving LLC", "$1,250,000.00")
    );
    assert_eq!(
        column("Acme Paving LLC", "$85,000.00"),
        column("Smith and Sons", "$79,900.00")
    );
    assert!(text.contains("\n\n3. Public comment\n4. Adjournment"));
    assert_eq!(missing_pages, None);
}

#[tokio::test]
async fn unusable_pdfs_have_distinct_typed_errors() {
    if pdftotext_missing() {
        return;
    }
    assert_eq!(extract_code(SCANNED).await, "web.pdf.no_text");
    assert_eq!(extract_code(ENCRYPTED).await, "web.pdf.encrypted");
    assert_eq!(
        extract_code(b"%PDF-1.7\n\0truncated").await,
        "web.pdf.unreadable"
    );
    let oversized = extract_text(PDFTOTEXT, AGENDA, 40).await.unwrap_err();
    assert_eq!(oversized.code.to_string(), "web.pdf.text_too_large");
}

/// About 11 KB that make an unlimited pdftotext use 2.4 GB: one page draws the
/// same long run-length-encoded line 100 times.
#[cfg(target_os = "linux")]
fn memory_hungry_pdf() -> Vec<u8> {
    let literal = |text: &str| {
        let hex: String = text.bytes().map(|byte| format!("{byte:02x}")).collect();
        format!("{:02x}{hex}", text.len() - 1)
    };
    let line = [
        literal("BT /F 9 Tf 50 50 Td ("),
        "8161".repeat(2000),
        literal(") Tj ET"),
        "80>".to_string(),
    ]
    .concat();
    let page = "1 0 0 1 0 12 cm /X Do ".repeat(100);
    let size = "[0 0 99999999 99999999]";
    format!(
        "%PDF-1.4
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Count 1 /Kids [4 0 R] >> endobj
3 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj
4 0 obj << /Type /Page /Parent 2 0 R /MediaBox {size} /Contents 5 0 R \
/Resources << /XObject << /X 6 0 R >> >> >> endobj
5 0 obj << /Length {} >>
stream
{page}
endstream endobj
6 0 obj << /Type /XObject /Subtype /Form /BBox {size} /Length {} \
/Resources << /Font << /F 3 0 R >> >> /Filter [/ASCIIHexDecode /RunLengthDecode] >>
stream
{line}
endstream endobj
trailer << /Root 1 0 R >>
",
        page.len(),
        line.len()
    )
    .into_bytes()
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_pdf_that_needs_too_much_memory_is_stopped() {
    if pdftotext_missing() {
        return;
    }
    let pdf = memory_hungry_pdf();
    assert!(pdf.len() < 16 * 1024);
    let error = extract_text(PDFTOTEXT, &pdf, MAX_TEXT_BYTES)
        .await
        .unwrap_err();
    assert_eq!(error.code.to_string(), "web.pdf.extraction_failed");
    assert!(error.message.contains("memory"), "{error}");
    assert!(!error.retryable, "the same PDF would fail again");
}

#[tokio::test]
async fn missing_program_error_says_what_to_install() {
    let error = extract_text("axon-test-no-such-program", AGENDA, MAX_TEXT_BYTES)
        .await
        .unwrap_err();
    assert_eq!(error.code.to_string(), "web.pdf.extractor_missing");
    assert!(error.message.contains("poppler-utils"), "{error}");
    assert!(error.retryable, "a saved copy of the PDF must survive this");
}

#[test]
fn undecodable_glyphs_are_not_text() {
    // Glyph numbers from a font without a Unicode map.
    let garbage = "7\u{3}\u{4}L\u{5}V\u{3}\u{6}W";
    assert_eq!(
        usable_text(garbage).unwrap_err().code.to_string(),
        "web.pdf.no_text"
    );
    // One stray control character must not make later stages see binary data.
    let kept = usable_text("Item 1\u{2} Road resurfacing contract\n").unwrap();
    assert_eq!(kept, "Item 1 Road resurfacing contract\n");
}

/// The real renderer over HTTP. A browser request fails the test instead of
/// starting Chrome.
struct HttpOnlyRender(ChromeRenderProvider);

#[async_trait::async_trait]
impl RenderProvider for HttpOnlyRender {
    async fn render(&self, request: RenderRequest) -> Result<RenderedResource> {
        assert_eq!(request.mode, RenderMode::Http, "a PDF must not need Chrome");
        self.0.render(request).await
    }

    async fn capabilities(&self) -> Result<ProviderCapability> {
        self.0.capabilities().await
    }
}

async fn scrape(
    path: &str,
    content_type: &str,
    body: &[u8],
    render_mode: &str,
) -> Result<SourceDocument> {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let server = serve(path, content_type, body).await;
    let mut plan = web_plan(&format!("{}{path}", server.base_url()), SourceScope::Page);
    plan.route
        .validated_options
        .values
        .insert("render_mode".to_string(), serde_json::json!(render_mode));
    adapter().scrape_document(&plan).await
}

async fn serve(path: &str, content_type: &str, body: &[u8]) -> MockServer {
    let server = MockServer::start_async().await;
    server
        .mock_async(|when, then| {
            when.method(GET).path(path);
            then.status(200)
                .header("content-type", content_type)
                .body(body);
        })
        .await;
    server
}

fn adapter() -> WebSourceAdapter {
    WebSourceAdapter::new(
        std::sync::Arc::new(HttpFetchProvider::new(HttpFetchConfig::default())),
        std::sync::Arc::new(HttpOnlyRender(ChromeRenderProvider::new(
            ChromeRenderConfig::default(),
        ))),
    )
}

#[tokio::test]
async fn pdf_becomes_a_plain_text_document_however_it_is_recognized() {
    if pdftotext_missing() {
        return;
    }
    for (path, content_type, render_mode) in [
        ("/agenda.PDF", "application/pdf", "auto_switch"),
        ("/ViewFile/Agenda/12", "application/pdf", "auto_switch"),
        (
            "/ViewFile/Agenda/12",
            "application/octet-stream",
            "auto_switch",
        ),
        ("/ViewFile/Agenda/12", "application/pdf", "http"),
        ("/ViewFile/Agenda/12", "text/html", "http"),
    ] {
        let case = format!("{path} {content_type} {render_mode}");
        let document = scrape(path, content_type, AGENDA, render_mode)
            .await
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        assert_eq!(document.content_kind, ContentKind::PlainText, "{case}");
        assert_eq!(document.mime_type.as_deref(), Some("text/plain"), "{case}");
        let ContentRef::InlineText { text } = &document.content else {
            panic!("{case}: {:?}", document.content);
        };
        assert!(text.contains("Acme Paving LLC   "), "{case}: {text}");
        assert_eq!(document.metadata["web_fetch_method"], "http_fetch");
    }
}

#[tokio::test]
async fn a_pdf_path_that_serves_html_stays_html() {
    let document = scrape(
        "/moved.pdf",
        "text/html",
        b"<html><body>File moved</body></html>",
        "auto_switch",
    )
    .await
    .expect("html document");
    assert_eq!(document.content_kind, ContentKind::Html);
}

#[tokio::test]
async fn a_scraped_document_carries_its_warnings() {
    if pdftotext_missing() {
        return;
    }
    let document = scrape("/packet.pdf", "application/pdf", MIXED, "http")
        .await
        .expect("readable pages");
    assert_eq!(
        document.metadata["web_warnings"][0]["code"],
        "web.pdf.pages_without_text"
    );
}

#[tokio::test]
async fn unusable_pdf_reports_its_redacted_url() {
    if pdftotext_missing() {
        return;
    }
    let error = scrape("/scan.pdf", "application/pdf", SCANNED, "auto_switch")
        .await
        .expect_err("a scan has no text");
    assert_eq!(error.code.to_string(), "web.pdf.no_text");
    assert!(error.message.contains("/scan.pdf"), "{error}");
    assert!(error.message.contains("OCR"), "{error}");
}

#[tokio::test]
async fn pages_without_text_are_reported_beside_the_document() {
    if pdftotext_missing() {
        return;
    }
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let server = serve("/packet.pdf", "application/pdf", MIXED).await;
    let plan = web_plan(&server.url("/packet.pdf"), SourceScope::Page);
    let items = adapter().discover(&plan).await.expect("manifest").items;
    let outcome = acquire_changed_items(
        &plan,
        &items,
        std::sync::Arc::new(HttpFetchProvider::new(HttpFetchConfig::default())),
        std::sync::Arc::new(HttpOnlyRender(ChromeRenderProvider::new(
            ChromeRenderConfig::default(),
        ))),
        None,
    )
    .await
    .expect("acquisition");

    assert_eq!(outcome.items.len(), 1, "the readable pages are kept");
    let [warning] = outcome.warnings.as_slice() else {
        panic!("{:?}", outcome.warnings);
    };
    assert_eq!(warning.code, "web.pdf.pages_without_text");
    assert_eq!(warning.severity, Severity::Warning);
    assert!(!warning.retryable);
    assert_eq!(
        warning.source_item_key.as_ref(),
        Some(&items[0].source_item_key)
    );
    assert_eq!(
        warning.message,
        "1 of 3 pages have no text layer, so their content is missing: page 2"
    );
    let long = pages_without_text(&format!("Agenda\u{c}{}", "\n\u{c}".repeat(23))).unwrap();
    assert!(long.starts_with("23 of 24 pages"), "{long}");
    assert!(long.ends_with(" 20, 21 and 3 more"), "{long}");
}
