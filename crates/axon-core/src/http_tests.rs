use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;

use crate::http::{
    LoopbackGuard, build_client, cdp_discovery_url, cdp_spider_connection_url,
    cdp_websocket_bearer_header, cdp_websocket_origin_is_authorized, normalize_url,
    ssrf_blacklist_patterns, validate_resolved_ips, validate_url,
};

// --- normalize_url tests ---

#[test]
fn normalize_url_adds_https_scheme_to_bare_host() {
    assert_eq!(normalize_url("example.com"), "https://example.com");
}

#[test]
fn normalize_url_adds_https_scheme_to_host_with_path() {
    assert_eq!(
        normalize_url("example.com/docs/install"),
        "https://example.com/docs/install"
    );
}

#[test]
fn normalize_url_preserves_existing_https_scheme() {
    assert_eq!(
        normalize_url("https://example.com/page"),
        "https://example.com/page"
    );
}

#[test]
fn normalize_url_preserves_existing_http_scheme() {
    assert_eq!(
        normalize_url("http://example.com/page"),
        "http://example.com/page"
    );
}

#[test]
fn normalize_url_preserves_path_and_query() {
    assert_eq!(
        normalize_url("example.com/path?key=value"),
        "https://example.com/path?key=value"
    );
}

#[test]
fn normalize_url_preserves_fragment() {
    assert_eq!(
        normalize_url("example.com/page#section"),
        "https://example.com/page#section"
    );
}

#[test]
fn normalize_url_trims_whitespace() {
    assert_eq!(normalize_url("  example.com  "), "https://example.com");
}

#[test]
fn normalize_url_returns_empty_for_empty_input() {
    assert_eq!(normalize_url(""), "");
}

#[test]
fn normalize_url_handles_localhost() {
    assert_eq!(normalize_url("localhost"), "https://localhost");
}

#[test]
fn normalize_url_handles_localhost_with_port() {
    // localhost:8080 contains a '.'-free host but starts with "localhost"
    assert_eq!(normalize_url("localhost:8080"), "https://localhost:8080");
}

#[test]
fn normalize_url_does_not_add_scheme_to_bare_text_with_spaces() {
    // A string with spaces is not a valid URL host — normalize_url leaves it as-is
    assert_eq!(normalize_url("not a url"), "not a url");
}

// --- Public URLs should be allowed ---

#[test]
fn validate_url_allows_public_https() {
    assert!(validate_url("https://example.com/").is_ok());
}

#[test]
fn validate_url_allows_public_http() {
    assert!(validate_url("http://example.com/page").is_ok());
}

// --- Loopback addresses ---

#[test]
fn validate_url_blocks_loopback_ipv4() {
    assert!(validate_url("http://127.0.0.1/").is_err());
}

#[test]
fn validate_url_blocks_localhost() {
    assert!(validate_url("http://localhost/").is_err());
}

#[test]
fn validate_url_blocks_ipv6_loopback() {
    assert!(validate_url("http://[::1]/").is_err());
}

// --- AWS metadata / link-local ---

#[test]
fn validate_url_blocks_aws_metadata() {
    assert!(validate_url("http://169.254.169.254/latest/meta-data/").is_err());
}

#[test]
fn validate_url_blocks_link_local_boundary() {
    // 169.254.169.253 is still in 169.254.0.0/16 — should be blocked
    assert!(validate_url("http://169.254.169.253/").is_err());
}

// --- RFC-6598 carrier-grade NAT range ---

#[test]
fn validate_url_blocks_100_64_carrier_grade_nat_lower_boundary() {
    assert!(validate_url("http://100.64.0.0/").is_err());
}

#[test]
fn validate_url_blocks_100_127_carrier_grade_nat_upper_boundary() {
    assert!(validate_url("http://100.127.255.255/").is_err());
}

#[test]
fn validate_url_allows_100_63_below_carrier_grade_nat() {
    assert!(validate_url("http://100.63.255.255/").is_ok());
}

#[test]
fn validate_url_allows_100_128_above_carrier_grade_nat() {
    assert!(validate_url("http://100.128.0.0/").is_ok());
}

// --- RFC-1918 private ranges ---

#[test]
fn validate_url_blocks_10_network() {
    assert!(validate_url("http://10.0.0.1/").is_err());
}

#[test]
fn validate_url_blocks_10_network_upper() {
    assert!(validate_url("http://10.255.255.255/").is_err());
}

#[test]
fn validate_url_blocks_172_16() {
    assert!(validate_url("http://172.16.0.1/").is_err());
}

#[test]
fn validate_url_allows_172_15() {
    // 172.15.255.255 is just below the 172.16.0.0/12 range — should ALLOW
    assert!(validate_url("http://172.15.255.255/").is_ok());
}

#[test]
fn validate_url_allows_172_32() {
    // 172.32.0.0 is just above the 172.16-31 range — should ALLOW
    assert!(validate_url("http://172.32.0.0/").is_ok());
}

#[test]
fn validate_url_blocks_192_168() {
    assert!(validate_url("http://192.168.0.1/").is_err());
}

// --- Blocked URL schemes ---

#[test]
fn validate_url_blocks_ftp() {
    assert!(validate_url("ftp://example.com/").is_err());
}

#[test]
fn validate_url_blocks_file() {
    assert!(validate_url("file:///etc/passwd").is_err());
}

#[test]
fn validate_url_blocks_data() {
    assert!(validate_url("data:text/plain,hello").is_err());
}

// --- TLD blocking ---

#[test]
fn validate_url_blocks_internal_tld() {
    assert!(validate_url("http://host.internal/").is_err());
}

#[test]
fn validate_url_blocks_local_tld() {
    assert!(validate_url("http://host.local/").is_err());
}

#[test]
fn validate_url_blocks_internal_tld_case_insensitive() {
    assert!(validate_url("http://HOST.INTERNAL/").is_err());
}

// --- Invalid URLs ---

#[test]
fn validate_url_blocks_invalid_url() {
    assert!(validate_url("not a valid url at all").is_err());
}

// --- IPv6 private ranges ---

#[test]
fn validate_url_blocks_ipv6_ula() {
    // fc00::1 is unique-local address (fc00::/7)
    assert!(validate_url("http://[fc00::1]/").is_err());
}

#[test]
fn validate_url_blocks_ipv6_link_local() {
    // fe80::1 is link-local (fe80::/10)
    assert!(validate_url("http://[fe80::1]/").is_err());
}

/// Compiled SSRF blacklist regexes — built once, reused across tests.
static COMPILED_SSRF_PATTERNS: LazyLock<Vec<regex::Regex>> = LazyLock::new(|| {
    ssrf_blacklist_patterns()
        .iter()
        .map(|p| regex::Regex::new(p).expect("ssrf blacklist pattern must compile"))
        .collect()
});

#[test]
fn ssrf_blacklist_blocks_localhost_with_query() {
    let url = "http://localhost?admin=true";
    let blocked = COMPILED_SSRF_PATTERNS.iter().any(|re| re.is_match(url));
    assert!(
        blocked,
        "localhost with query string should be blocked by blacklist"
    );
}

// --- cdp_discovery_url tests ---

#[test]
fn cdp_discovery_url_http_appends_json_version() {
    assert_eq!(
        cdp_discovery_url("http://127.0.0.1:6000"),
        Some("http://127.0.0.1:6000/json/version".to_string())
    );
}

#[test]
fn cdp_discovery_url_ws_converts_to_http_and_appends() {
    assert_eq!(
        cdp_discovery_url("ws://axon-chrome:9222"),
        Some("http://axon-chrome:9222/json/version".to_string())
    );
}

#[test]
fn cdp_discovery_url_preserves_non_root_path() {
    // Already has /json/version — must not double-append.
    assert_eq!(
        cdp_discovery_url("http://127.0.0.1:6000/json/version"),
        Some("http://127.0.0.1:6000/json/version".to_string())
    );
}

#[test]
fn cdp_discovery_url_rejects_unsupported_scheme() {
    assert_eq!(cdp_discovery_url("ftp://host:21/"), None);
    assert_eq!(cdp_discovery_url("file:///etc/hosts"), None);
}

#[test]
fn cdp_discovery_url_wss_converts_to_https() {
    assert_eq!(
        cdp_discovery_url("wss://secure-host:443"),
        Some("https://secure-host:443/json/version".to_string())
    );
}

#[test]
fn cdp_discovery_url_ws_with_existing_path_preserved() {
    // Pre-resolved ws:// URL with browser UUID path: path must not be clobbered.
    let ws = "ws://127.0.0.1:9222/devtools/browser/abc-123";
    let result = cdp_discovery_url(ws);
    assert_eq!(
        result,
        Some("http://127.0.0.1:9222/devtools/browser/abc-123".to_string())
    );
}

#[test]
fn cdp_websocket_bearer_requires_the_configured_origin() {
    let header = cdp_websocket_bearer_header(
        "https://chrome.example:8443",
        "wss://chrome.example:8443/devtools/browser/opaque",
        "secret",
    )
    .expect("same origin should receive authorization");
    assert_eq!(header.to_str().unwrap(), "Bearer secret");
    assert!(header.is_sensitive());

    for websocket_url in [
        "wss://other.example:8443/devtools/browser/opaque",
        "wss://chrome.example:9443/devtools/browser/opaque",
        "ws://chrome.example:8443/devtools/browser/opaque",
        "wss://127.0.0.1:8443/devtools/browser/opaque",
    ] {
        assert_eq!(
            cdp_websocket_bearer_header("https://chrome.example:8443", websocket_url, "secret"),
            None,
            "authorization leaked to {websocket_url}"
        );
    }
}

#[test]
fn cdp_websocket_origin_rejects_remote_redirects_but_allows_local_rewrites() {
    assert!(cdp_websocket_origin_is_authorized(
        "https://chrome.example:8443",
        "wss://chrome.example:8443/devtools/browser/opaque"
    ));
    assert!(!cdp_websocket_origin_is_authorized(
        "https://chrome.example:8443",
        "wss://attacker.example:8443/devtools/browser/opaque"
    ));
    assert!(!cdp_websocket_origin_is_authorized(
        "https://chrome.example:8443",
        "ws://chrome.example:8443/devtools/browser/opaque"
    ));
    assert!(cdp_websocket_origin_is_authorized(
        "http://localhost:6000",
        "ws://127.0.0.1:9222/devtools/browser/opaque"
    ));
}

#[test]
fn cdp_websocket_origin_allows_another_port_only_on_the_same_plaintext_host() {
    // The bundled container answers discovery on 6000 and serves CDP on 9222.
    assert!(cdp_websocket_origin_is_authorized(
        "http://axon-chrome:6000",
        "ws://axon-chrome:9222/devtools/browser/opaque"
    ));
    for websocket_url in [
        "ws://127.0.0.1:9222/devtools/browser/opaque",
        "ws://attacker.example:9222/devtools/browser/opaque",
        "wss://axon-chrome:9222/devtools/browser/opaque",
        "ws://user:pass@axon-chrome:9222/devtools/browser/opaque",
    ] {
        assert!(
            !cdp_websocket_origin_is_authorized("http://axon-chrome:6000", websocket_url),
            "accepted {websocket_url}"
        );
    }
    assert!(!cdp_websocket_origin_is_authorized(
        "https://chrome.example:8443",
        "wss://chrome.example:9443/devtools/browser/opaque"
    ));
    assert_eq!(
        cdp_websocket_bearer_header(
            "http://axon-chrome:6000",
            "ws://axon-chrome:9222/devtools/browser/opaque",
            "secret"
        ),
        None,
        "the bearer token must stay on the exact configured origin"
    );
}

#[tokio::test]
async fn cross_host_discovery_error_names_both_addresses_and_the_override() {
    let error = cdp_spider_connection_url(
        "http://user:hunter2@axon-chrome:6000", // gitleaks:allow - synthetic redaction fixture
        "ws://127.0.0.1:9222/devtools/browser/opaque",
        None,
    )
    .await
    .unwrap_err();
    for expected in [
        "unauthorized WebSocket origin",
        "http://axon-chrome:6000",
        "ws://127.0.0.1:9222",
        "HOSTNAME_OVERRIDE",
    ] {
        assert!(error.contains(expected), "missing {expected}: {error}");
    }
    assert!(!error.contains("hunter2"), "{error}");
}

#[test]
fn cdp_websocket_bearer_compares_effective_ports_and_rejects_bad_tokens() {
    assert!(
        cdp_websocket_bearer_header(
            "http://chrome.example",
            "ws://chrome.example:80/devtools/browser/opaque",
            "secret"
        )
        .is_some()
    );
    assert!(
        cdp_websocket_bearer_header(
            "https://chrome.example:443",
            "wss://chrome.example/devtools/browser/opaque",
            "secret"
        )
        .is_some()
    );
    assert_eq!(
        cdp_websocket_bearer_header(
            "https://chrome.example",
            "wss://chrome.example/devtools/browser/opaque",
            "bad\r\ntoken"
        ),
        None
    );
}

#[test]
fn ssrf_blacklist_blocks_localhost_with_fragment() {
    let url = "https://localhost#secret";
    let blocked = COMPILED_SSRF_PATTERNS.iter().any(|re| re.is_match(url));
    assert!(
        blocked,
        "localhost with fragment should be blocked by blacklist"
    );
}

/// Proves the same DNS resolver used in production is active in test builds.
/// The request deliberately skips `validate_url()`; denial must therefore come
/// from connect-time resolution rather than the parse-time guard.
#[tokio::test]
async fn dns_rebinding_toctou_is_blocked_by_real_test_resolver() {
    let client = build_client(2, None).expect("guarded client should build");
    let error = client
        .get("http://localhost:9/connect-time-ssrf")
        .send()
        .await
        .expect_err("connect-time resolver must reject loopback DNS answers");
    let diagnostic = format!("{error:?}");
    assert!(
        diagnostic.contains("SSRF: DNS response"),
        "expected resolver denial rather than an ordinary connection failure: {diagnostic}"
    );
}

#[tokio::test]
async fn dns_resolver_honors_explicit_test_loopback_policy() {
    let server = httpmock::MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/resolver-test");
            then.status(204);
        })
        .await;
    let _guard = LoopbackGuard::allow();
    let client = build_client(2, None).expect("guarded client should build");
    let url = server
        .url("/resolver-test")
        .replace("127.0.0.1", "localhost");

    let response = client
        .get(url)
        .send()
        .await
        .expect("explicit test loopback policy should permit the mock server");

    assert_eq!(response.status(), reqwest::StatusCode::NO_CONTENT);
    mock.assert_async().await;
}

#[test]
fn resolved_hostname_ips_reject_private_addresses() {
    let err = validate_resolved_ips(
        "attacker.example",
        [
            IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)),
            IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
        ],
    )
    .unwrap_err();

    assert!(
        err.to_string().contains("127.0.0.1"),
        "expected loopback address in error: {err}"
    );
}

#[test]
fn resolved_hostname_ips_reject_ipv6_unique_local_addresses() {
    let err = validate_resolved_ips(
        "attacker.example",
        [IpAddr::V6(Ipv6Addr::new(0xfd00, 0, 0, 0, 0, 0, 0, 1))],
    )
    .unwrap_err();

    assert!(
        err.to_string().contains("fd00"),
        "expected unique-local address in error: {err}"
    );
}

#[test]
fn repeated_resolution_fails_closed_when_public_name_rebinds_private() {
    let host = "rebind.example";
    assert!(validate_resolved_ips(host, [IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))]).is_ok());
    assert!(
        validate_resolved_ips(host, [IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))]).is_err(),
        "a later resolution must not inherit an earlier allow decision"
    );
}

#[test]
fn mixed_public_and_private_resolution_fails_closed() {
    let result = validate_resolved_ips(
        "mixed.example",
        [
            IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)),
            IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
        ],
    );
    assert!(result.is_err(), "any blocked answer must deny the target");
}

/// Verifies that public IPs pass and private IPs fail parse-time validation.
#[test]
fn validate_url_accepts_public_ip_rejects_private() {
    assert!(
        validate_url("http://93.184.216.34/").is_ok(),
        "public IP should pass validation"
    );
    assert!(validate_url("http://10.0.0.1/").is_err());
    assert!(validate_url("http://192.168.1.1/").is_err());
}

/// Verifies the LazyLock SSRF pattern compilation works and all patterns are valid.
#[test]
fn ssrf_blacklist_patterns_compile_once() {
    let patterns = &*COMPILED_SSRF_PATTERNS;
    assert!(
        !patterns.is_empty(),
        "SSRF blacklist should have at least one pattern"
    );
    assert_eq!(
        patterns.len(),
        ssrf_blacklist_patterns().len(),
        "compiled pattern count must match raw pattern count"
    );
    assert!(
        patterns
            .iter()
            .any(|re| re.is_match("http://127.0.0.1/admin")),
        "loopback URL should match at least one SSRF pattern"
    );
}

// --- IPv4-mapped IPv6 bypass tests ---

#[test]
fn validate_url_rejects_ipv4_mapped_ipv6_loopback() {
    assert!(
        validate_url("http://[::ffff:127.0.0.1]/").is_err(),
        "::ffff:127.0.0.1 must be blocked as loopback"
    );
}

#[test]
fn validate_url_rejects_ipv4_mapped_ipv6_link_local() {
    assert!(
        validate_url("http://[::ffff:169.254.0.1]/").is_err(),
        "::ffff:169.254.0.1 must be blocked as link-local"
    );
}

#[test]
fn validate_url_rejects_ipv4_mapped_ipv6_private() {
    assert!(
        validate_url("http://[::ffff:10.0.0.1]/").is_err(),
        "::ffff:10.0.0.1 must be blocked as private"
    );
    assert!(
        validate_url("http://[::ffff:192.168.1.1]/").is_err(),
        "::ffff:192.168.1.1 must be blocked as private"
    );
    assert!(
        validate_url("http://[::ffff:172.16.0.1]/").is_err(),
        "::ffff:172.16.0.1 must be blocked as private"
    );
    assert!(
        validate_url("http://[::ffff:100.64.0.1]/").is_err(),
        "::ffff:100.64.0.1 must be blocked as carrier-grade NAT"
    );
}

#[test]
fn validate_url_allows_ipv4_mapped_ipv6_public() {
    assert!(
        validate_url("http://[::ffff:93.184.216.34]/").is_ok(),
        "::ffff: with public IPv4 should be allowed"
    );
}

/// Chrome 153 answers 500 to a CDP handshake whose Host header is a name other
/// than `localhost`, so a container name has to be dialed by its address.
#[tokio::test]
async fn cdp_connection_dials_a_named_host_by_address() {
    use super::cdp::cdp_url_by_address;

    // Only IPv4 answers here, so a name that resolves to IPv6 first falls through.
    let chrome = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = chrome.local_addr().unwrap().port();
    let dialed = cdp_url_by_address(&format!("ws://localhost.:{port}/devtools/browser/id"))
        .await
        .unwrap();
    let dialed = url::Url::parse(&dialed).unwrap();
    assert!(
        dialed
            .host_str()
            .unwrap()
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok(),
        "{dialed}"
    );
    assert_eq!(dialed.port(), Some(port));
    assert_eq!(dialed.path(), "/devtools/browser/id");

    for unchanged in [
        "ws://localhost:9222/devtools/browser/id",
        "ws://172.19.0.3:9222/devtools/browser/id",
        "wss://chrome.example.com/devtools/browser/id",
    ] {
        assert_eq!(cdp_url_by_address(unchanged).await.unwrap(), unchanged);
    }
}

#[tokio::test]
#[allow(clippy::result_large_err)] // tungstenite's handshake callback fixes this Result error type.
async fn spider_cdp_relay_injects_bearer_and_forwards_messages() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_url = format!(
        "ws://{}/devtools/browser/relay-contract",
        listener.local_addr().unwrap()
    );
    let (authorization_tx, authorization_rx) = tokio::sync::oneshot::channel();
    let upstream_task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut authorization_tx = Some(authorization_tx);
        let mut websocket = tokio_tungstenite::accept_hdr_async(
            stream,
            move |request: &tokio_tungstenite::tungstenite::handshake::server::Request,
                  response| {
                let bearer = request
                    .headers()
                    .get(reqwest::header::AUTHORIZATION)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_string);
                let _ = authorization_tx.take().unwrap().send(bearer);
                Ok(response)
            },
        )
        .await
        .unwrap();
        let message = websocket.next().await.unwrap().unwrap();
        websocket.send(message).await.unwrap();
    });

    let relay_url =
        cdp_spider_connection_url(&upstream_url, &upstream_url, Some("relay-contract-token"))
            .await
            .unwrap();
    assert!(!relay_url.contains("relay-contract-token"));
    let (mut client, _) = tokio_tungstenite::connect_async(relay_url.as_str())
        .await
        .unwrap();
    client
        .send(Message::Text("round-trip".into()))
        .await
        .unwrap();
    assert_eq!(
        client.next().await.unwrap().unwrap(),
        Message::Text("round-trip".into())
    );
    assert_eq!(
        authorization_rx.await.unwrap().as_deref(),
        Some("Bearer relay-contract-token")
    );
    upstream_task.await.unwrap();

    let second_connection = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        tokio_tungstenite::connect_async(relay_url.as_str()),
    )
    .await;
    assert!(
        !matches!(second_connection, Ok(Ok(_))),
        "authenticated CDP relay must stop accepting after its first session"
    );
}

#[tokio::test]
async fn spider_cdp_connection_rejects_cross_origin_discovery() {
    let error = cdp_spider_connection_url(
        "https://chrome.example:8443",
        "wss://attacker.example:8443/devtools/browser/stolen",
        None,
    )
    .await
    .unwrap_err();
    assert!(error.contains("unauthorized WebSocket origin"));
}

#[test]
fn empty_dns_answer_is_a_lookup_failure_not_a_policy_denial() {
    let error =
        crate::http::ssrf::screen_resolved_addrs("empty.example", Vec::new(), false).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(!error.to_string().contains("SSRF"), "{error}");

    let blocked = vec!["10.0.0.1:0".parse().unwrap()];
    let error =
        crate::http::ssrf::screen_resolved_addrs("private.example", blocked, false).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
}
