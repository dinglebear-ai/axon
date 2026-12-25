use super::*;

#[tokio::test]
async fn authenticated_fallback_requires_a_validated_websocket() {
    let error = spider_fallback_url(
        "https://chrome.example:8443",
        "https://chrome.example:8443/json/version",
        Some("secret"),
    )
    .await
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("refusing unauthenticated fallback")
    );
}

#[tokio::test]
async fn fallback_rejects_a_cross_origin_websocket() {
    let error = spider_fallback_url(
        "https://chrome.example:8443",
        "wss://attacker.example:8443/devtools/browser/stolen",
        None,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("unauthorized WebSocket origin"));
}

#[tokio::test]
async fn refused_socket_fails_quickly_and_names_the_address() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = closed.local_addr().unwrap();
    drop(closed);
    let cfg = Config {
        chrome_remote_url: Some(format!("ws://{address}/devtools/browser/dead")),
        ..Config::default()
    };

    let error = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        spider_screenshot_with_options(&cfg, "http://127.0.0.1/", 800, 600, false),
    )
    .await
    .expect("a refused socket must not enter Spider's reconnect loop")
    .expect_err("a refused socket must fail");

    assert!(error.to_string().contains(&address.to_string()), "{error}");
}

#[tokio::test]
async fn failed_discovery_reaches_the_screenshot_error() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let server = httpmock::MockServer::start_async().await;
    server
        .mock_async(|when, then| {
            when.path("/json/version");
            then.status(500);
        })
        .await;
    let cfg = Config {
        chrome_remote_url: Some(server.base_url()),
        ..Config::default()
    };

    let error = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        spider_screenshot_with_options(&cfg, "http://127.0.0.1/", 800, 600, false),
    )
    .await
    .expect("failed discovery must not enter Spider's reconnect loop")
    .expect_err("failed discovery must fail");

    assert!(error.to_string().contains("500"), "{error}");
}
