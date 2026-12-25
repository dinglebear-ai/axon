use super::*;

fn chrome_cfg(remote_url: Option<&str>) -> Config {
    Config {
        render_mode: RenderMode::Chrome,
        chrome_remote_url: remote_url.map(str::to_string),
        chrome_bootstrap_timeout_ms: 200,
        chrome_bootstrap_retries: 0,
        ..Config::default()
    }
}

#[tokio::test]
async fn unset_remote_warns_without_marking_unreachable() {
    let outcome = bootstrap_chrome_runtime(&chrome_cfg(None)).await;

    assert!(!outcome.remote_ready);
    assert!(!outcome.remote_unreachable);
    assert!(outcome.resolved_ws_url.is_none());
    assert!(outcome.warnings.iter().any(|w| w.contains("unset")));
}

#[tokio::test]
async fn dead_remote_is_marked_unreachable_after_retries() {
    // Port 9 (discard) on loopback is not listening in any test environment.
    let outcome = bootstrap_chrome_runtime(&chrome_cfg(Some("http://127.0.0.1:9"))).await;

    assert!(!outcome.remote_ready);
    assert!(outcome.remote_unreachable);
    assert!(outcome.resolved_ws_url.is_none());
    assert!(outcome.warnings.iter().any(|w| w.contains("unreachable")));
}

#[tokio::test]
async fn ws_url_short_circuits_the_probe() {
    let ws = "ws://127.0.0.1:1/devtools/browser/test";
    let outcome = bootstrap_chrome_runtime(&chrome_cfg(Some(ws))).await;

    assert!(outcome.remote_ready);
    assert!(!outcome.remote_unreachable);
    assert_eq!(outcome.resolved_ws_url.as_deref(), Some(ws));
}

#[test]
fn apply_outcome_installs_the_resolved_ws_url() {
    let mut cfg = chrome_cfg(Some("http://127.0.0.1:6000"));
    let outcome = ChromeBootstrapOutcome {
        remote_ready: true,
        resolved_ws_url: Some("ws://127.0.0.1:9222/devtools/browser/x".to_string()),
        remote_unreachable: false,
        warnings: Vec::new(),
    };

    apply_bootstrap_outcome(&mut cfg, &outcome);

    assert_eq!(
        cfg.chrome_remote_url.as_deref(),
        Some("ws://127.0.0.1:9222/devtools/browser/x")
    );
}

#[test]
fn apply_outcome_clears_an_unreachable_remote() {
    let mut cfg = chrome_cfg(Some("http://127.0.0.1:6000"));
    let outcome = ChromeBootstrapOutcome {
        remote_ready: false,
        resolved_ws_url: None,
        remote_unreachable: true,
        warnings: Vec::new(),
    };

    apply_bootstrap_outcome(&mut cfg, &outcome);

    assert!(cfg.chrome_remote_url.is_none());
}

#[test]
fn apply_outcome_leaves_config_untouched_when_the_socket_was_rejected() {
    let mut cfg = chrome_cfg(Some("http://axon-chrome:6000"));
    let outcome = ChromeBootstrapOutcome {
        remote_ready: false,
        resolved_ws_url: None,
        remote_unreachable: false,
        warnings: Vec::new(),
    };

    apply_bootstrap_outcome(&mut cfg, &outcome);

    assert_eq!(
        cfg.chrome_remote_url.as_deref(),
        Some("http://axon-chrome:6000")
    );
}

async fn discovery_server(websocket_url: Option<&str>) -> httpmock::MockServer {
    let server = httpmock::MockServer::start_async().await;
    let websocket_url = websocket_url.map_or_else(
        || format!("ws://{}/devtools/browser/x", server.address()),
        str::to_string,
    );
    server
        .mock_async(|when, then| {
            when.method(httpmock::Method::GET).path("/json/version");
            then.status(200)
                .json_body(serde_json::json!({ "webSocketDebuggerUrl": websocket_url }));
        })
        .await;
    server
}

#[tokio::test]
async fn socket_on_another_host_is_not_accepted_or_called_unreachable() {
    let server = discovery_server(Some("ws://attacker.example:9222/devtools/browser/x")).await;

    let mut cfg = chrome_cfg(Some(&server.base_url()));
    let outcome = bootstrap_chrome_runtime(&cfg).await;
    apply_bootstrap_outcome(&mut cfg, &outcome);

    assert!(!outcome.remote_ready);
    assert!(!outcome.remote_unreachable);
    assert!(outcome.resolved_ws_url.is_none());
    assert_eq!(cfg.chrome_remote_url, Some(server.base_url()));
    let warnings = outcome.warnings.join("\n");
    assert!(
        warnings.contains("ws://attacker.example:9222"),
        "{warnings}"
    );
    assert!(warnings.contains("HOSTNAME_OVERRIDE"), "{warnings}");
}

#[tokio::test]
#[serial_test::serial]
#[allow(unsafe_code)]
async fn probe_runs_inside_a_container() {
    let server = discovery_server(None).await;
    let original = std::env::var("AXON_IN_CONTAINER").ok();
    // SAFETY: serialized test-only mutation, restored below.
    unsafe { std::env::set_var("AXON_IN_CONTAINER", "1") };
    let outcome = bootstrap_chrome_runtime(&chrome_cfg(Some(&server.base_url()))).await;
    // SAFETY: as above.
    unsafe {
        match original {
            Some(value) => std::env::set_var("AXON_IN_CONTAINER", value),
            None => std::env::remove_var("AXON_IN_CONTAINER"),
        }
    }
    assert!(outcome.remote_ready, "{:?}", outcome.warnings);
}

#[test]
fn bearer_token_holds_the_socket_to_the_exact_configured_origin() {
    let remote = "http://axon-chrome:6000";
    let other_port = "ws://axon-chrome:9222/devtools/browser/x";

    assert!(accept_socket(remote, other_port, None).is_ok());
    assert!(accept_socket(remote, other_port, Some("")).is_ok());
    assert!(accept_socket(remote, other_port, Some("secret")).is_err());
    assert!(accept_socket(remote, "ws://axon-chrome:6000/x", Some("secret")).is_ok());
}
