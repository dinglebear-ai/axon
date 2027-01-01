use super::*;

fn meta() -> AuthServerMetadata {
    AuthServerMetadata {
        authorization_endpoint: "https://axon.example.com/authorize".to_string(),
        token_endpoint: "https://axon.example.com/token".to_string(),
        registration_endpoint: Some("https://axon.example.com/register".to_string()),
        native_callback_endpoint: Some("https://axon.example.com/native/callback".to_string()),
        native_poll_endpoint_v2: Some("https://axon.example.com/native/poll".to_string()),
        native_authorization_start_media_type: Some(NATIVE_START_MEDIA_TYPE.to_string()),
    }
}

#[test]
fn discovery_url_appends_well_known_path() {
    assert_eq!(
        discovery_url("https://axon.example.com/"),
        "https://axon.example.com/.well-known/oauth-authorization-server"
    );
}

#[test]
fn metadata_deserializes_ignoring_extra_fields_and_optional_registration() {
    let json = r#"{
        "issuer": "https://axon.example.com",
        "authorization_endpoint": "https://axon.example.com/authorize",
        "token_endpoint": "https://axon.example.com/token",
        "registration_endpoint": "https://axon.example.com/register",
        "jwks_uri": "https://axon.example.com/jwks",
        "response_types_supported": ["code"]
    }"#;
    let parsed: AuthServerMetadata = serde_json::from_str(json).unwrap();
    assert_eq!(parsed.token_endpoint, "https://axon.example.com/token");
    assert_eq!(
        parsed.registration_endpoint.as_deref(),
        Some("https://axon.example.com/register")
    );
    assert!(parsed.native_callback_endpoint.is_none());
    assert!(parsed.native_poll_endpoint_v2.is_none());

    let native = r#"{
        "issuer": "https://axon.example.com",
        "authorization_endpoint": "https://axon.example.com/authorize",
        "token_endpoint": "https://axon.example.com/token",
        "registration_endpoint": "https://axon.example.com/register",
        "native_callback_endpoint": "https://axon.example.com/native/callback",
        "native_poll_endpoint_v2": "https://axon.example.com/native/poll"
    }"#;
    let parsed: AuthServerMetadata = serde_json::from_str(native).unwrap();
    assert_eq!(
        parsed.native_callback_endpoint.as_deref(),
        Some("https://axon.example.com/native/callback")
    );
    assert_eq!(
        parsed.native_poll_endpoint_v2.as_deref(),
        Some("https://axon.example.com/native/poll")
    );

    // DCR-disabled server omits registration_endpoint → None, not a parse error.
    let no_dcr = r#"{
        "issuer": "https://axon.example.com",
        "authorization_endpoint": "https://axon.example.com/authorize",
        "token_endpoint": "https://axon.example.com/token"
    }"#;
    let parsed: AuthServerMetadata = serde_json::from_str(no_dcr).unwrap();
    assert!(parsed.registration_endpoint.is_none());
}

#[test]
fn token_response_deserializes_with_and_without_refresh() {
    let with = r#"{"access_token":"a","token_type":"Bearer","expires_in":3600,"refresh_token":"r","scope":"axon:read axon:write"}"#;
    let parsed: TokenResponse = serde_json::from_str(with).unwrap();
    assert_eq!(parsed.refresh_token.as_ref().map(|s| s.expose()), Some("r"));
    assert_eq!(parsed.expires_in, 3600);

    let without = r#"{"access_token":"a","token_type":"Bearer","expires_in":3600,"scope":"axon:read axon:write"}"#;
    let parsed: TokenResponse = serde_json::from_str(without).unwrap();
    assert!(parsed.refresh_token.is_none());
}

#[test]
fn token_response_debug_redacts_tokens() {
    let parsed: TokenResponse = serde_json::from_str(
        r#"{"access_token":"secret-a","token_type":"Bearer","expires_in":3600,"refresh_token":"secret-r","scope":"axon:read"}"#,
    )
    .unwrap();
    let rendered = format!("{parsed:?}");
    assert!(!rendered.contains("secret-a"));
    assert!(!rendered.contains("secret-r"));
}

#[test]
fn require_secure_url_allows_https_and_loopback_http_only() {
    assert!(require_secure_url("https://axon.example.com/token").is_ok());
    assert!(require_secure_url("http://127.0.0.1:8001/token").is_ok());
    assert!(require_secure_url("http://[::1]:8001/token").is_ok());
    assert!(require_secure_url("http://localhost:8001/token").is_ok());
    assert!(require_secure_url("http://axon.example.com/token").is_err()); // cleartext non-loopback
    assert!(require_secure_url("file:///etc/passwd").is_err());
    assert!(require_secure_url("not a url").is_err());
}

#[test]
fn authorize_url_carries_all_required_pkce_params() {
    let url = build_authorize_url(
        &meta(),
        "client-123",
        "http://127.0.0.1:7777/callback",
        "axon:read axon:write",
        "state-xyz",
        "challenge-abc",
    )
    .unwrap();
    assert!(url.starts_with("https://axon.example.com/authorize?"));
    assert!(url.contains("response_type=code"));
    assert!(url.contains("client_id=client-123"));
    assert!(url.contains("code_challenge=challenge-abc"));
    assert!(url.contains("code_challenge_method=S256"));
    assert!(url.contains("state=state-xyz"));
    assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A7777%2Fcallback"));
    assert!(url.contains("scope=axon%3Aread+axon%3Awrite"));
}

#[test]
fn registration_body_wraps_single_redirect_uri() {
    assert_eq!(
        registration_body("http://127.0.0.1:7777/callback"),
        serde_json::json!({ "redirect_uris": ["http://127.0.0.1:7777/callback"] })
    );
}

#[test]
fn token_forms_have_required_fields() {
    let auth = authorization_code_form(
        "code-1",
        "client-123",
        "http://127.0.0.1:7777/callback",
        "verifier-1",
    );
    assert!(auth.contains(&("grant_type", "authorization_code".to_string())));
    assert!(auth.contains(&("code", "code-1".to_string())));
    assert!(auth.contains(&("client_id", "client-123".to_string())));
    assert!(auth.contains(&("redirect_uri", "http://127.0.0.1:7777/callback".to_string())));
    assert!(auth.contains(&("code_verifier", "verifier-1".to_string())));

    let refresh = refresh_form("client-123", "refresh-1");
    assert!(refresh.contains(&("grant_type", "refresh_token".to_string())));
    assert!(refresh.contains(&("refresh_token", "refresh-1".to_string())));
    assert!(refresh.contains(&("client_id", "client-123".to_string())));
}

#[test]
fn grant_rejection_only_for_definitive_codes_not_transient_4xx() {
    use reqwest::StatusCode;
    // Definitive grant rejections → clear the session.
    assert!(is_grant_rejection(StatusCode::BAD_REQUEST));
    assert!(is_grant_rejection(StatusCode::UNAUTHORIZED));
    assert!(is_grant_rejection(StatusCode::FORBIDDEN));
    assert!(is_grant_rejection(StatusCode::GONE));
    // Transient — must NOT wipe a valid OAuth session.
    assert!(!is_grant_rejection(StatusCode::TOO_MANY_REQUESTS)); // 429
    assert!(!is_grant_rejection(StatusCode::REQUEST_TIMEOUT)); // 408
    assert!(!is_grant_rejection(StatusCode::INTERNAL_SERVER_ERROR)); // 500
    assert!(!is_grant_rejection(StatusCode::SERVICE_UNAVAILABLE)); // 503
}

#[tokio::test]
async fn poll_native_code_times_out_stalled_response_within_budget() {
    let listener = tokio::net::TcpListener::bind(("localhost", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    let _server = tokio::spawn(async move {
        let Ok((socket, _)) = listener.accept().await else {
            return;
        };
        tokio::time::sleep(Duration::from_secs(5)).await;
        drop(socket);
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap();
    let start = tokio::time::Instant::now();
    let err = poll_native_code(
        &client,
        &format!("http://localhost:{port}/native/poll"),
        &Secret::from("fixture-poll-token"),
        Duration::from_millis(100),
    )
    .await
    .unwrap_err();

    assert!(err.contains("timed out"), "unexpected error: {err}");
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn native_metadata_is_bound_to_server_origin() {
    assert!(
        require_same_origin(
            "https://axon.example.com",
            "https://axon.example.com/native/poll"
        )
        .is_ok()
    );
    assert!(
        require_same_origin(
            "https://axon.example.com",
            "https://other.example.com/native/poll"
        )
        .is_err()
    );
    assert!(
        require_same_origin(
            "https://axon.example.com",
            "https://axon.example.com/native/poll?token=unexpected"
        )
        .is_err()
    );
}

#[tokio::test]
async fn native_start_and_poll_use_the_v2_private_handoff() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", socket.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for (expected, body) in [
            (
                "GET /authorize ",
                r#"{"authorization_url":"https://provider.example/authorize","poll_token":"fixture-private"}"#,
            ),
            ("POST /native/poll ", r#"{"code":"fixture-code"}"#),
        ] {
            let (mut stream, _) = socket.accept().await.unwrap();
            let mut received = Vec::new();
            loop {
                let mut bytes = [0; 2048];
                let n = stream.read(&mut bytes).await.unwrap();
                assert!(n > 0);
                received.extend_from_slice(&bytes[..n]);
                let req = String::from_utf8_lossy(&received);
                if let Some((header, body)) = req.split_once("\r\n\r\n") {
                    let length = header
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if body.len() >= length {
                        break;
                    }
                }
            }
            let req = String::from_utf8_lossy(&received);
            assert!(req.starts_with(expected));
            if expected.starts_with("GET") {
                assert!(req.to_ascii_lowercase().contains(NATIVE_START_MEDIA_TYPE));
            } else {
                assert!(
                    req.split_once("\r\n\r\n")
                        .unwrap()
                        .1
                        .contains(r#""poll_token":"fixture-private""#)
                );
                assert!(!req.lines().next().unwrap().contains("fixture-private"));
            }
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).await.unwrap();
        }
    });
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    let start = start_native(&client, &format!("{origin}/authorize"))
        .await
        .unwrap();
    assert_eq!(
        start.authorization_url,
        "https://provider.example/authorize"
    );
    let code = poll_native_code(
        &client,
        &format!("{origin}/native/poll"),
        &start.poll_token,
        Duration::from_secs(2),
    )
    .await
    .unwrap();
    assert_eq!(code, "fixture-code");
    server.await.unwrap();
}
