use super::*;

#[test]
fn normal_browser_work_retains_the_network_idle_timeout_floor() {
    let cfg = Config {
        render_mode: RenderMode::Chrome,
        request_timeout_ms: Some(20_000),
        chrome_network_idle_timeout_secs: 15,
        ..Config::default()
    };
    let mut website = Website::new("https://example.com/");

    apply_spider_browser_defaults_with_timeout(
        &cfg,
        &mut website,
        RenderMode::Chrome,
        BrowserTimeoutPolicy::FloorForBrowserWork,
    );

    assert_eq!(
        website.configuration.request_timeout,
        Some(Duration::from_secs(50))
    );
    assert!(
        !website.configuration.modify_headers,
        "Chrome refuses a page's scripts when its headers are set for it"
    );
    assert_eq!(
        website
            .configuration
            .enhancements
            .get(spider::configuration::CrawlEnhancement::PointerAssist),
        Some(false)
    );
    let content_wait = website.configuration.wait_for.as_ref();
    let content_wait = content_wait.and_then(|wait| wait.dom.as_ref());
    assert_eq!(
        content_wait.and_then(|wait| wait.timeout),
        Some(Duration::from_secs(5))
    );
}

#[test]
fn map_browser_work_can_request_an_exact_short_deadline() {
    let cfg = Config {
        render_mode: RenderMode::Chrome,
        request_timeout_ms: Some(8_000),
        chrome_network_idle_timeout_secs: 1,
        ..Config::default()
    };
    let mut website = Website::new("https://example.com/");

    apply_spider_browser_defaults_with_timeout(
        &cfg,
        &mut website,
        RenderMode::Chrome,
        BrowserTimeoutPolicy::Exact,
    );

    assert_eq!(
        website.configuration.request_timeout,
        Some(Duration::from_secs(8))
    );
}

#[tokio::test]
async fn preresolved_ws_url_is_wired_as_the_chrome_connection() {
    let ws = "ws://127.0.0.1:1/devtools/browser/test";
    let cfg = Config {
        render_mode: RenderMode::AutoSwitch,
        chrome_remote_url: Some(ws.to_string()),
        ..Config::default()
    };
    let website = Website::new("https://example.com/");

    // AutoSwitch skips the Chrome-mode `.build()` so no browser is launched.
    let website = configure_spider_browser(
        &cfg,
        website,
        RenderMode::AutoSwitch,
        BrowserTimeoutPolicy::FloorForBrowserWork,
    )
    .await
    .expect("configure must succeed");

    assert_eq!(
        website.configuration.chrome_connection_url.as_deref(),
        Some(ws)
    );
}

#[tokio::test]
async fn authenticated_rendered_source_uses_the_local_spider_relay() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream = format!(
        "ws://{}/devtools/browser/render-contract",
        listener.local_addr().unwrap()
    );
    let connection = spider_connection_url(&upstream, &upstream, Some("render-contract-token"))
        .await
        .expect("authenticated render configuration must succeed");
    assert_ne!(connection, upstream);
    assert!(connection.starts_with("ws://127.0.0.1:"));
}

#[tokio::test]
async fn unreachable_remote_leaves_the_chrome_connection_unset() {
    let cfg = Config {
        render_mode: RenderMode::AutoSwitch,
        chrome_remote_url: Some("http://127.0.0.1:9".to_string()),
        ..Config::default()
    };
    let website = Website::new("https://example.com/");

    let website = configure_spider_browser(
        &cfg,
        website,
        RenderMode::AutoSwitch,
        BrowserTimeoutPolicy::FloorForBrowserWork,
    )
    .await
    .expect("configure must succeed");

    // The dead endpoint must NOT be wired in: spider would redial it and then
    // degrade to a browserless HTTP crawl instead of launching local Chrome.
    assert!(website.configuration.chrome_connection_url.is_none());
}

#[tokio::test]
async fn http_renders_never_ask_for_a_browser() {
    let server = httpmock::MockServer::start_async().await;
    let discovery = server
        .mock_async(|when, then| {
            when.path("/json/version");
            then.status(200);
        })
        .await;
    let cfg = Config {
        render_mode: RenderMode::Http,
        chrome_remote_url: Some(server.base_url()),
        ..Config::default()
    };

    configure_spider_browser(
        &cfg,
        Website::new("https://example.com/"),
        RenderMode::Http,
        BrowserTimeoutPolicy::FloorForBrowserWork,
    )
    .await
    .expect("configure must succeed");

    discovery.assert_calls_async(0).await;
}

#[tokio::test]
async fn socket_on_another_host_fails_chrome_renders_but_not_http_first_ones() {
    let server = httpmock::MockServer::start_async().await;
    server
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/json/version");
            then.status(200).json_body(serde_json::json!({
                "webSocketDebuggerUrl": "ws://attacker.example:9222/devtools/browser/x"
            }));
        })
        .await;
    let configure = async |mode| {
        let cfg = Config {
            render_mode: mode,
            chrome_remote_url: Some(server.base_url()),
            ..Config::default()
        };
        configure_spider_browser(
            &cfg,
            Website::new("https://example.com/"),
            mode,
            BrowserTimeoutPolicy::FloorForBrowserWork,
        )
        .await
        .map_err(|error| error.to_string())
    };

    let Err(error) = configure(RenderMode::Chrome).await else {
        panic!("an explicit Chrome render must fail");
    };
    assert!(error.contains("ws://attacker.example:9222"), "{error}");
    assert!(error.contains("HOSTNAME_OVERRIDE"), "{error}");

    let website = configure(RenderMode::AutoSwitch)
        .await
        .expect("an HTTP-first render does not need Chrome");
    assert!(website.configuration.chrome_connection_url.is_none());
}
