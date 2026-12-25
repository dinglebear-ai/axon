use spider::url::Url;
use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapScope {
    pub(crate) host: String,
    pub(crate) path_prefix: Option<String>,
}

pub fn canonicalize_url_for_dedupe(url: &str) -> Option<String> {
    let mut parsed = Url::parse(url).ok()?;
    parsed.set_fragment(None);

    match (parsed.scheme(), parsed.port()) {
        ("http", Some(80)) | ("https", Some(443)) => {
            let _ = parsed.set_port(None);
        }
        _ => {}
    }

    let path = parsed.path().to_string();
    if path.len() > 1 {
        let normalized_path = path.trim_end_matches('/').to_string();
        parsed.set_path(&normalized_path);
    }

    Some(parsed.to_string())
}

/// Remove URL credentials from operator-visible and persisted reporting data.
pub(crate) fn sanitize_url_for_reporting(raw: &str) -> String {
    let Ok(mut url) = Url::parse(raw) else {
        return "<invalid-url>".to_string();
    };
    let _ = url.set_username("");
    let _ = url.set_password(None);
    if url.query().is_some() {
        url.set_query(Some("redacted"));
    }
    url.set_fragment(None);
    url.to_string()
}

/// Remove URL credentials and query values, plus known secret shapes, from a
/// provider message before it is reported.
pub(crate) fn redact_urls(text: &str) -> String {
    let redacted: String = text
        .split_inclusive(char::is_whitespace)
        .map(|token| {
            let Some(separator) = token.find("://") else {
                return token.to_string();
            };
            let start = token[..separator]
                .char_indices()
                .rfind(|(_, c)| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')))
                .map_or(0, |(index, c)| index + c.len_utf8());
            // Trailing prose punctuation belongs to the message, not the URL.
            let url = token[start..].trim_end_matches(|c: char| {
                c.is_whitespace()
                    || matches!(c, ')' | ']' | '>' | '"' | '\'' | ',' | ';' | ':' | '.')
            });
            format!(
                "{}{}{}",
                &token[..start],
                sanitize_url_for_reporting(url),
                &token[start + url.len()..]
            )
        })
        .collect();
    axon_core::redact::redact_secrets(&redacted)
}

/// Describe an error with its full cause chain (DNS, refused, TLS), with
/// credentials and query values removed from any URL it mentions.
pub(crate) fn describe_error(error: &(dyn std::error::Error + 'static)) -> String {
    redact_urls(&axon_core::error::error_chain(error))
}

/// Whether sending a request failed in a way that can pass: a timeout, or a
/// refused or dropped connection. A refusal by the SSRF address guard is final;
/// the guard raises its own `PermissionDenied`, without an OS error code.
pub(crate) fn is_retryable_transport_error(error: &reqwest::Error) -> bool {
    let mut cause = std::error::Error::source(error);
    while let Some(current) = cause {
        if current.downcast_ref::<std::io::Error>().is_some_and(|io| {
            io.kind() == std::io::ErrorKind::PermissionDenied && io.raw_os_error().is_none()
        }) {
            return false;
        }
        cause = current.source();
    }
    error.is_timeout() || error.is_request()
}

/// Strip a leading `www.` label, case-insensitively.
///
/// `www.example.com` and `example.com` are the same site in practice: hosts
/// routinely 301 between the two, and a sitemap often lists only one form.
/// Comparing them literally drops every URL served under the other form.
pub(crate) fn apex_host(host: &str) -> &str {
    match host.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("www.") => &host[4..],
        _ => host,
    }
}

/// True when two hosts denote the same site, ignoring ASCII case and a leading
/// `www.` on either side.
pub(crate) fn hosts_match(candidate: &str, scope_host: &str) -> bool {
    apex_host(candidate).eq_ignore_ascii_case(apex_host(scope_host))
}

pub fn normalize_map_candidate_url(
    raw: &str,
    scope: &MapScope,
    drop_query: bool,
) -> Option<String> {
    if is_junk_discovered_url(raw) {
        return None;
    }

    let mut parsed = Url::parse(raw).ok()?;
    parsed.set_fragment(None);

    if drop_query {
        parsed.set_query(None);
    }

    let host = parsed.host_str()?;
    if !hosts_match(host, &scope.host) {
        return None;
    }

    if let Some(prefix) = scope.path_prefix.as_deref() {
        let path = parsed.path();
        if path != prefix
            && !path
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('/') || rest.starts_with('-'))
        {
            return None;
        }
    }

    canonicalize_url_for_dedupe(parsed.as_ref())
}

pub fn is_excluded_url_path(url: &str, excludes: &[String]) -> bool {
    if excludes.is_empty() {
        return false;
    }
    let path = Url::parse(url)
        .ok()
        .map(|u| u.path().to_string())
        .unwrap_or_else(|| "/".to_string());
    is_excluded_path_or_first_segment_relative(&path, excludes)
}

pub(crate) fn is_excluded_path_or_first_segment_relative(path: &str, excludes: &[String]) -> bool {
    if excludes
        .iter()
        .any(|prefix| is_path_prefix_excluded(path, prefix))
    {
        return true;
    }

    let Some(rest) = path
        .trim_start_matches('/')
        .split_once('/')
        .map(|(_, rest)| format!("/{rest}"))
    else {
        return false;
    };
    excludes
        .iter()
        .any(|prefix| is_path_prefix_excluded(&rest, prefix))
}

fn is_path_prefix_excluded(path: &str, prefix: &str) -> bool {
    let normalized: Cow<'_, str> = if prefix.starts_with('/') {
        Cow::Borrowed(prefix)
    } else {
        Cow::Owned(format!("/{prefix}"))
    };
    let boundary = normalized.trim_end_matches('/');
    if boundary.is_empty() {
        return false;
    }
    path == boundary
        || path
            .strip_prefix(boundary)
            .is_some_and(|rest| rest.starts_with('/') || rest.starts_with('-'))
}

pub fn regex_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 8);
    for ch in value.chars() {
        match ch {
            '.' | '+' | '*' | '?' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\'
            | '-' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// Derive a whitelist regex pattern that scopes a crawl to the directory
/// subtree of `start_url`.
///
/// Returns `None` when the URL path is `/` or a single non-empty segment
/// (e.g. `/docs`), since those are already broad enough — no scoping needed.
///
/// Example: `https://ai.google.dev/api/python/google/generativeai/GenerativeModel`
/// → `^https?://ai\.google\.dev/api/python/google/generativeai(/|$)`
pub(crate) fn derive_auto_whitelist_pattern(
    start_url: &str,
) -> Option<spider::compact_str::CompactString> {
    let parsed = Url::parse(start_url).ok()?;
    let host = parsed.host_str()?;
    let path = parsed.path();

    // Find the directory prefix. A segment with a '.' is a file (e.g. `os.path.html`);
    // use its parent. An extension-less segment is a directory endpoint (e.g. `/docs/registry`,
    // `/api/GenerativeModel`); use the full path including that segment.
    let dir_prefix = if path.ends_with('/') {
        path.to_string()
    } else {
        let last_segment = path.rsplit('/').next().unwrap_or("");
        if last_segment.contains('.') {
            // Looks like a file — scope to its containing directory.
            let slash_pos = path.rfind('/')?;
            format!("{}/", &path[..slash_pos])
        } else {
            // Extension-less segment is a directory endpoint — scope to the full path.
            format!("{}/", path)
        }
    };

    // Count meaningful segments (non-empty parts after splitting on '/').
    let segment_count = dir_prefix.split('/').filter(|s| !s.is_empty()).count();

    // Root ("/") or single segment ("/docs/") — no auto-scoping.
    if segment_count <= 1 {
        return None;
    }

    // Strip trailing slash from the prefix for the regex (we add `(/|$)` ourselves).
    let prefix_for_regex = dir_prefix.trim_end_matches('/');
    let pattern = format!(
        "^https?://{}{}(/|$)",
        regex_escape(host),
        regex_escape(prefix_for_regex),
    );
    Some(spider::compact_str::CompactString::from(pattern))
}

pub(super) fn build_exclude_blacklist_patterns(
    start_url: &str,
    excludes: &[String],
) -> Vec<String> {
    let host_pattern = Url::parse(start_url)
        .ok()
        .and_then(|u| u.host_str().map(regex_escape))
        .unwrap_or_else(|| "[^/]+".to_string());

    excludes
        .iter()
        .flat_map(|prefix| {
            let normalized: Cow<'_, str> = if prefix.starts_with('/') {
                Cow::Borrowed(prefix)
            } else {
                Cow::Owned(format!("/{prefix}"))
            };
            let root_pattern = format!(
                "^https?://{}{}(?:/|-|$|\\?|#)",
                host_pattern,
                regex_escape(&normalized)
            );
            let first_segment_relative_pattern = format!(
                "^https?://{}/[^/?#]+{}(?:/|-|$|\\?|#)",
                host_pattern,
                regex_escape(&normalized)
            );
            [root_pattern, first_segment_relative_pattern]
        })
        .collect()
}

/// Extract the host portion from an absolute URL, stripping any port number.
///
/// Returns `None` for relative URLs (no `://`). Handles IPv6 bracket addresses
/// by leaving them intact when port-stripping would be ambiguous.
pub(super) fn extract_link_host(url: &str) -> Option<&str> {
    let i = url.find("://")?;
    let after = &url[i + 3..];
    let end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let host_and_port = &after[..end];
    // Strip decimal port number when present; leave IPv6 bracket addresses intact.
    if !host_and_port.starts_with('[')
        && let Some(colon) = host_and_port.rfind(':')
    {
        let port_str = &host_and_port[colon + 1..];
        if !port_str.is_empty() && port_str.bytes().all(|b| b.is_ascii_digit()) {
            return Some(&host_and_port[..colon]);
        }
    }
    Some(host_and_port)
}

/// Returns `true` if the URL is garbage extracted from minified JS/CSS bundles
/// rather than a real hyperlink.
///
/// Spider's link extractor pulls anything that resembles a relative path from
/// page content — including `<script>` tags and inline JS. This produces URLs
/// like `https://example.com/belonging%20toclaimed%20that%3Cmeta%20name=` or
/// `https://example.com/$%7BshareBaseUrl%7D/s/$%7BshareId%7D`.
///
/// Heuristics (applied to the full URL, then path-only):
/// - URL length > 2048 (standard browser limit)
/// - HTML-encoded ampersand (`&amp;`) — URL came from unescaped HTML source and
///   was never decoded; these always 404 because the server expects `&`, not `&amp;`
/// - Encoded HTML tags: `%3C` (`<`) or `%3E` (`>`)
/// - Template literals: `%7B` (`{`) or `%7D` (`}`)
/// - 3+ encoded spaces (`%20`) — prose, not a URL
/// - JS concatenation artifacts: `'%20` or `%20'`
pub fn is_junk_discovered_url(url: &str) -> bool {
    if url.len() > 2048 {
        return true;
    }

    // HTML-encoded ampersand: appears when spider extracts links from raw HTML
    // without decoding entities. Real URLs never contain the literal string "&amp;".
    if url.contains("&amp;") {
        return true;
    }

    let path = url_path_portion(url);

    // Encoded HTML tags: < or > never appear in real URL paths.
    if path.contains("%3C") || path.contains("%3c") || path.contains("%3E") || path.contains("%3e")
    {
        return true;
    }

    // Template literal variables: { or } from JS `${variable}` expressions.
    if path.contains("%7B") || path.contains("%7b") || path.contains("%7D") || path.contains("%7d")
    {
        return true;
    }

    // 3+ encoded spaces in path = extracted prose, not a URL.
    // Real URLs use hyphens/underscores for word separation.
    if path.matches("%20").count() >= 3 {
        return true;
    }

    // JS string concatenation: `' + var + '` shows up as `'%20+%20var%20+%20'`.
    if path.contains("'%20") || path.contains("%20'") {
        return true;
    }

    false
}

/// Extract the path portion of a URL (between host and query/fragment).
/// For relative URLs (no scheme), treats the whole string up to `?` or `#` as path.
fn url_path_portion(url: &str) -> &str {
    let after_host = match url.find("://") {
        Some(i) => {
            let rest = &url[i + 3..];
            let path_start = rest.find('/').unwrap_or(rest.len());
            &rest[path_start..]
        }
        None => url,
    };
    let end = after_host
        .find('?')
        .or_else(|| after_host.find('#'))
        .unwrap_or(after_host.len());
    &after_host[..end]
}

#[cfg(test)]
#[path = "url_utils_proptest_tests.rs"]
mod url_utils_proptest;

#[cfg(test)]
#[path = "url_utils_tests.rs"]
mod tests;
