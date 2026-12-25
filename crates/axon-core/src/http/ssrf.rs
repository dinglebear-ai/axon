//! SSRF protection: URL validation and IP range blocking.

mod audit;

pub use audit::{validate_resolved_ips_with_audit, validate_url_with_audit};
// Shared by both reqwest and the wreq resolver so every resolver denial is audited.
pub(crate) use audit::record_resolver_denial;

use spider::url::Url;
use std::net::IpAddr;

#[cfg(all(feature = "test-util", debug_assertions))]
fn e2e_dns_override(host: &str) -> Option<Vec<IpAddr>> {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    static CALLS: LazyLock<Mutex<HashMap<String, usize>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let encoded = std::env::var("AXON_E2E_DNS_SEQUENCE").ok()?;
    let (_, values) = encoded.split(';').find_map(|entry| {
        let (name, values) = entry.split_once('=')?;
        (name == host).then_some((name, values))
    })?;
    let sequence: Vec<IpAddr> = values
        .split(',')
        .filter_map(|value| value.parse().ok())
        .collect();
    if sequence.is_empty() {
        return None;
    }
    let mut calls = CALLS.lock().ok()?;
    let index = calls.entry(host.to_string()).or_default();
    let value = sequence[(*index).min(sequence.len() - 1)];
    *index += 1;
    Some(vec![value])
}

#[cfg(not(all(feature = "test-util", debug_assertions)))]
fn e2e_dns_override(_host: &str) -> Option<Vec<IpAddr>> {
    None
}

use super::error::HttpError;
use super::normalize::normalize_url;

// Test-only thread-local flag: when set, `validate_url` permits loopback
// addresses so httpmock servers on 127.0.0.1 can be reached by tests. The
// `test-util` feature exposes the helpers to dependent integration tests, but
// `loopback_bypass_enabled` requires `debug_assertions`; a release build with
// `test-util` therefore cannot enable the SSRF bypass.
//
// Thread-local avoids cross-thread races with SSRF tests that assert
// loopback is blocked. Code that spawns tokio tasks (e.g. JoinSet) must
// propagate the flag via `get_allow_loopback()` + `set_allow_loopback()`
// in the spawned task.
#[cfg(any(test, feature = "test-util"))]
thread_local! {
    static ALLOW_LOOPBACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Set the thread-local loopback bypass flag. Only available in test builds.
#[cfg(any(test, feature = "test-util"))]
pub fn set_allow_loopback(allow: bool) {
    ALLOW_LOOPBACK.with(|c| c.set(allow));
}

/// Read the thread-local loopback bypass flag. Only available in test builds.
/// Used by code that spawns tasks to propagate the flag to child threads.
#[cfg(any(test, feature = "test-util"))]
pub fn get_allow_loopback() -> bool {
    ALLOW_LOOPBACK.with(|c| c.get())
}

/// Test-only guard that restores the previous thread-local loopback bypass.
#[cfg(any(test, feature = "test-util"))]
pub struct LoopbackGuard(bool);

#[cfg(any(test, feature = "test-util"))]
impl LoopbackGuard {
    pub fn set(allow: bool) -> Self {
        let previous = get_allow_loopback();
        set_allow_loopback(allow);
        Self(previous)
    }

    pub fn allow() -> Self {
        Self::set(true)
    }

    pub fn block() -> Self {
        Self::set(false)
    }
}

#[cfg(any(test, feature = "test-util"))]
impl Drop for LoopbackGuard {
    fn drop(&mut self) {
        set_allow_loopback(self.0);
    }
}

/// Reject URLs that would allow SSRF attacks.
///
/// Blocks:
/// - Non-http/https schemes
/// - Loopback addresses (127.0.0.0/8, ::1)
/// - Link-local addresses (169.254.0.0/16, fe80::/10)
/// - RFC-1918 private ranges (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16)
/// - `.internal` and `.local` TLDs
///
/// # Errors
///
/// Returns `Err` if the URL is malformed, uses a non-HTTP(S) scheme, uses a
/// blocked host, or contains a literal blocked IP address.
///
/// # DNS Rebinding (TOCTOU — MITIGATED)
///
/// This function performs hostname-level checks only (blocked names, TLDs, literal IPs).
/// The DNS rebinding TOCTOU window is closed by `SsrfBlockingResolver`, which is wired
/// into the reqwest HTTP client via `ClientBuilder::dns_resolver()`. The resolver re-runs
/// `check_ip()` on every IP that the OS returns, at the moment the TCP connection is
/// established — the same instant reqwest would connect. This means even a TTL-0 DNS
/// record that flips to `127.0.0.1` after `validate_url()` is caught at connection time.
///
/// Test profiles may explicitly allow loopback with `LoopbackGuard` for local
/// mock servers. The real resolver remains installed in tests, and release
/// builds ignore the test-util loopback flag even if that feature is enabled.
///
/// As defence-in-depth, `ssrf_blacklist_patterns()` is also applied to
/// discovered URLs during crawl via spider's `with_blacklist_url()`.
pub fn validate_url(url: &str) -> Result<(), HttpError> {
    parse_validated_http_url(url)?;
    Ok(())
}

fn parse_http_url(url: &str) -> Result<Url, HttpError> {
    let normalized = normalize_url(url);
    let parsed = Url::parse(&normalized).map_err(|_| HttpError::InvalidUrl(url.to_string()))?;

    match parsed.scheme() {
        "http" | "https" => {}
        s => return Err(HttpError::BlockedScheme(s.to_string())),
    }

    Ok(parsed)
}

fn validate_host(url: &str, host: Option<&str>) -> Result<(), HttpError> {
    let host = host.ok_or_else(|| HttpError::InvalidUrl(url.to_string()))?;

    // Block localhost and .internal/.local TLDs
    let lower = host.to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") {
        return Err(HttpError::BlockedHost(host.to_string()));
    }
    if lower.ends_with(".internal") || lower.ends_with(".local") {
        return Err(HttpError::BlockedHost(host.to_string()));
    }

    // Use host_str() + parse::<IpAddr>() directly. Do NOT use
    // spider::url::Host::Ipv4/Ipv6 enum variants — they silently fail for IPv6
    // (confirmed production bug, see CLAUDE.md).
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<IpAddr>() {
        check_ip(ip)?;
    }

    Ok(())
}

fn parse_validated_http_url(url: &str) -> Result<Url, HttpError> {
    let parsed = parse_http_url(url)?;
    validate_host(url, parsed.host_str())?;
    Ok(parsed)
}

/// Validate a URL and reject hostnames that resolve to Axon's blocked SSRF IP
/// ranges.
///
/// This is used before handing URLs to Spider, whose HTTP stack does not use
/// Axon's reqwest `SsrfBlockingResolver`.
pub async fn validate_url_with_dns(url: &str) -> Result<(), HttpError> {
    let parsed = parse_validated_http_url(url)?;
    let host = parsed
        .host_str()
        .ok_or_else(|| HttpError::InvalidUrl(url.to_string()))?;

    let bare_host = host.trim_start_matches('[').trim_end_matches(']');
    if bare_host.parse::<IpAddr>().is_ok() {
        return Ok(());
    }

    let port = parsed.port_or_known_default().unwrap_or(80);
    if let Some(ips) = e2e_dns_override(host) {
        return validate_resolved_ips(host, ips);
    }
    let addrs = tokio::net::lookup_host((host, port))
        .await
        .map_err(|error| HttpError::DnsResolution {
            host: host.to_string(),
            error: error.to_string(),
        })?;
    validate_resolved_ips(host, addrs.map(|addr| addr.ip()))
}

pub fn validate_resolved_ips(
    host: &str,
    ips: impl IntoIterator<Item = IpAddr>,
) -> Result<(), HttpError> {
    for ip in ips {
        if check_ip(ip).is_err() {
            return Err(HttpError::BlockedResolvedIp {
                host: host.to_string(),
                ip,
            });
        }
    }
    Ok(())
}

/// SSRF IP validation — checks loopback, link-local, RFC-1918 private,
/// carrier-grade NAT (100.64.0.0/10), and IPv4-mapped IPv6 addresses.
/// Extracted as a named function (not a closure) so the IPv4-mapped branch can
/// recurse into the IPv4 checks.
fn check_ip(ip: IpAddr) -> Result<(), HttpError> {
    check_ip_with_loopback_policy(ip, loopback_bypass_enabled())
}

fn loopback_bypass_enabled() -> bool {
    #[cfg(any(test, all(feature = "test-util", debug_assertions)))]
    {
        ALLOW_LOOPBACK.with(|c| c.get())
    }
    #[cfg(not(any(test, all(feature = "test-util", debug_assertions))))]
    {
        false
    }
}

fn check_ip_with_loopback_policy(ip: IpAddr, allow_loopback: bool) -> Result<(), HttpError> {
    if ip.is_loopback() && allow_loopback {
        return Ok(());
    }
    if ip.is_loopback() || ip.is_unspecified() {
        return Err(HttpError::BlockedIpRange(ip));
    }
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            let is_link_local = a == 169 && b == 254;
            let is_carrier_grade_nat = a == 100 && (64..=127).contains(&b);
            let is_private =
                a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168);
            if is_link_local || is_carrier_grade_nat || is_private {
                return Err(HttpError::BlockedIpRange(IpAddr::V4(v4)));
            }
        }
        IpAddr::V6(v6) => {
            // IPv4-mapped IPv6 (::ffff:x.x.x.x) — extract the embedded IPv4
            // and apply the same private/loopback/link-local checks. Without this,
            // ::ffff:127.0.0.1 bypasses the V4 branch entirely.
            if let Some(mapped_v4) = v6.to_ipv4_mapped() {
                return check_ip_with_loopback_policy(IpAddr::V4(mapped_v4), allow_loopback);
            }

            // Block unique-local (fc00::/7) and link-local (fe80::/10)
            let segs = v6.segments();
            let is_unique_local = segs[0] & 0xfe00 == 0xfc00;
            let is_link_local_v6 = segs[0] & 0xffc0 == 0xfe80;
            if is_unique_local || is_link_local_v6 {
                return Err(HttpError::BlockedIpRange(IpAddr::V6(v6)));
            }
        }
    }
    Ok(())
}

/// SSRF defence-in-depth patterns for spider.rs `with_blacklist_url()`.
///
/// Covers RFC-1918 private ranges, carrier-grade NAT, loopback, link-local, and
/// IPv6 private addresses.
/// Use alongside `validate_url()` on the seed URL so discovered URLs are also blocked.
pub fn ssrf_blacklist_patterns() -> &'static [&'static str] {
    &[
        r"^https?://127\.",
        r"^https?://10\.",
        r"^https?://100\.(6[4-9]|[78][0-9]|9[0-9]|1[01][0-9]|12[0-7])\.",
        r"^https?://192\.168\.",
        r"^https?://172\.(1[6-9]|2[0-9]|3[01])\.",
        r"^https?://169\.254\.",
        r"^https?://0\.",
        r"^https?://localhost([^a-zA-Z0-9]|$)",
        r"^https?://\[::1\]",
        r"^https?://\[::ffff:",
        r"^https?://\[fe80:",
        r"^https?://\[fc[0-9a-f]{2}:",
        r"^https?://\[fd[0-9a-f]{2}:",
    ]
}

/// A DNS resolver that validates each resolved IP against the SSRF blocklist.
///
/// Plugged into the reqwest HTTP client via `ClientBuilder::dns_resolver()` to
/// close the DNS rebinding TOCTOU window: [`check_ip`] runs at actual TCP connection
/// time, on the same IPs that reqwest will dial. This eliminates the gap between
/// [`validate_url`]'s parse-time check and reqwest's connect-time DNS resolution.
///
/// Passed directly (without `Arc::new`) — reqwest 0.13's `dns_resolver()` accepts
/// any `R: Resolve + 'static` via the `IntoResolve` blanket impl, so wrapping in
/// `Arc` is no longer required.
///
/// Test builds use this same resolver. When a test explicitly enables the
/// loopback test utility, the allowance is captured when the client is built so
/// the asynchronous resolver task does not depend on thread-local execution.
pub(crate) struct SsrfBlockingResolver {
    allow_loopback: bool,
}

impl SsrfBlockingResolver {
    pub(crate) fn for_current_policy() -> Self {
        Self {
            allow_loopback: loopback_bypass_enabled(),
        }
    }
}

impl reqwest::dns::Resolve for SsrfBlockingResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_owned();
        let allow_loopback = self.allow_loopback;
        Box::pin(async move {
            type DnsError = Box<dyn std::error::Error + Send + Sync>;

            let addrs: Vec<std::net::SocketAddr> = if let Some(ips) = e2e_dns_override(&host) {
                ips.into_iter()
                    .map(|ip| std::net::SocketAddr::new(ip, 0))
                    .collect()
            } else {
                tokio::net::lookup_host(format!("{host}:0"))
                    .await
                    .map_err(|e| Box::new(e) as DnsError)?
                    .collect()
            };

            let allowed = screen_resolved_addrs(&host, addrs, allow_loopback)?;
            Ok(Box::new(allowed.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// SSRF blacklist patterns pre-converted to `CompactString` for spider's
/// `with_blacklist_url()`. Computed once via `LazyLock` to avoid repeated
/// allocation on every call. Callers that need a `Vec` for spider's API
/// can `.to_vec()` the returned slice.
pub fn ssrf_blacklist_compact_strings() -> &'static [spider::compact_str::CompactString] {
    use std::sync::LazyLock;
    static PATTERNS: LazyLock<Vec<spider::compact_str::CompactString>> = LazyLock::new(|| {
        ssrf_blacklist_patterns()
            .iter()
            .copied()
            .map(Into::into)
            .collect()
    });
    &PATTERNS
}

/// Refuse a resolver answer that is empty or contains any blocked address.
pub(crate) fn screen_resolved_addrs(
    host: &str,
    addrs: Vec<std::net::SocketAddr>,
    allow_loopback: bool,
) -> Result<Vec<std::net::SocketAddr>, std::io::Error> {
    let (allowed, blocked): (Vec<_>, Vec<_>) = addrs
        .into_iter()
        .partition(|addr| check_ip_with_loopback_policy(addr.ip(), allow_loopback).is_ok());

    if blocked.is_empty() && allowed.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("host '{host}' did not resolve to any address"),
        ));
    }
    if !blocked.is_empty() {
        // This is the connect-time SSRF enforcement point for every fetch made
        // through the shared reqwest client (see the module doc on
        // `validate_url`). Record the denial per the security contract's "SSRF
        // Policy" audit requirement before failing the connection.
        record_resolver_denial(host, blocked.iter().map(|addr| addr.ip()).collect());
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("SSRF: DNS response for '{host}' contains blocked IP ranges"),
        ));
    }

    Ok(allowed)
}
