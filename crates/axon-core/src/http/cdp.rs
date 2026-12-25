//! Chrome DevTools Protocol discovery URL construction.

use crate::config::parse::docker::running_in_container;
use crate::config::parse::is_docker_service_host;
use futures_util::{SinkExt, StreamExt};
use spider::url::Url;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const CDP_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

const SPIDER_CDP_RELAY_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const SPIDER_CDP_RELAY_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const SPIDER_CDP_RELAY_MAX_CONNECTIONS: usize = 16;

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

/// Return whether a discovered CDP socket is an authorized target for the
/// configured Chrome endpoint.
///
/// Exact origins are always accepted. A non-TLS endpoint may advertise another
/// port on the same host, because the bundled container answers discovery on
/// its management port and serves CDP on another; loopback names count as one
/// host. Discovery may never move the handshake to another host, and a TLS
/// endpoint may not change port. This does not authorize sending credentials:
/// see [`cdp_websocket_bearer_header`], which requires the exact origin.
pub fn cdp_websocket_origin_is_authorized(remote_url: &str, websocket_url: &str) -> bool {
    let Ok(remote) = Url::parse(remote_url) else {
        return false;
    };
    let Ok(websocket) = Url::parse(websocket_url) else {
        return false;
    };
    if !remote.username().is_empty()
        || remote.password().is_some()
        || !websocket.username().is_empty()
        || websocket.password().is_some()
    {
        return false;
    }
    let Some(remote_host) = remote.host_str() else {
        return false;
    };
    let Some(websocket_host) = websocket.host_str() else {
        return false;
    };
    let expected_ws_scheme = match remote.scheme() {
        "http" | "ws" => "ws",
        "https" | "wss" => "wss",
        _ => return false,
    };
    if websocket.scheme() == expected_ws_scheme
        && remote_host == websocket_host
        && remote.port_or_known_default() == websocket.port_or_known_default()
    {
        return true;
    }
    expected_ws_scheme == "ws"
        && websocket.scheme() == "ws"
        && (remote_host == websocket_host
            || (is_loopback_host(remote_host) && is_loopback_host(websocket_host)))
}

/// Check a discovered CDP socket and explain how to repair a rejected one.
///
/// Only scheme, host, and port are reported, so credentials in the configured
/// URL and the browser's session path stay out of the message.
pub fn check_cdp_websocket_origin(remote_url: &str, websocket_url: &str) -> Result<(), String> {
    if cdp_websocket_origin_is_authorized(remote_url, websocket_url) {
        return Ok(());
    }
    Err(format!(
        "Chrome discovery returned an unauthorized WebSocket origin: configured {}, advertised \
         {}. The advertised host must match the configured host; set HOSTNAME_OVERRIDE on the \
         Chrome container to the host name in AXON_CHROME_REMOTE_URL",
        display_origin(remote_url),
        display_origin(websocket_url)
    ))
}

fn display_origin(raw: &str) -> String {
    let Ok(url) = Url::parse(raw) else {
        return "<invalid URL>".to_string();
    };
    let host = url.host_str().unwrap_or_default();
    match url.port_or_known_default() {
        Some(port) => format!("{}://{host}:{port}", url.scheme()),
        None => format!("{}://{host}", url.scheme()),
    }
}

fn chrome_bearer_token() -> Option<String> {
    std::env::var("AXON_CHROME_BEARER_TOKEN")
        .ok()
        .filter(|token| !token.is_empty())
}

/// Resolve the CDP WebSocket URL advertised by the configured Chrome endpoint.
///
/// A `ws://` / `wss://` URL is already resolved and is returned unchanged.
/// Otherwise this fetches `/json/version` and reads `webSocketDebuggerUrl`. On
/// a host, a loopback endpoint that advertises a Docker service name is
/// rewritten to `127.0.0.1`. The result is not authorized yet: check it with
/// [`check_cdp_websocket_origin`] or connect with [`connect_cdp_websocket`].
pub async fn resolve_cdp_ws_url(remote_url: &str) -> Result<String, String> {
    if remote_url.starts_with("ws://") || remote_url.starts_with("wss://") {
        return Ok(remote_url.to_string());
    }
    let endpoint = display_origin(remote_url);
    let failed = |reason: String| format!("Chrome discovery at {endpoint} failed: {reason}");
    let discovery_url = cdp_discovery_url(remote_url)
        .ok_or_else(|| failed("AXON_CHROME_REMOTE_URL is not a valid URL".to_string()))?;

    // Chrome is an operator-configured internal provider. The public-fetch
    // client intentionally rejects private, loopback, and Tailscale addresses,
    // so use the no-redirect internal client for discovery.
    let client = super::internal_service_no_redirect_http_client()
        .map_err(|error| failed(error.to_string()))?;
    let mut request = client.get(&discovery_url);
    if let Some(token) = chrome_bearer_token() {
        request = request.bearer_auth(token);
    }
    let response = request
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| failed(error.without_url().to_string()))?;
    let body: serde_json::Value = super::read_response_json_bounded(response, 1024 * 1024)
        .await
        .map_err(|error| failed(error.to_string()))?;
    let mut websocket = body
        .get("webSocketDebuggerUrl")
        .and_then(serde_json::Value::as_str)
        .and_then(|url| Url::parse(url).ok())
        .ok_or_else(|| failed("no valid webSocketDebuggerUrl in the response".to_string()))?;

    let configured_loopback =
        Url::parse(remote_url).is_ok_and(|url| url.host_str().is_some_and(is_loopback_host));
    if configured_loopback
        && !running_in_container()
        && websocket.host_str().is_some_and(is_docker_service_host)
    {
        let _ = websocket.set_host(Some("127.0.0.1"));
    }
    Ok(websocket.to_string())
}

/// Replace the host name in a plaintext CDP URL with its address.
///
/// Chrome serves the DevTools socket only when the Host header is an address or
/// `localhost`, so a container name gets a 500. TLS endpoints are gateways that
/// need their name. Dialing finds the address that answers when there are more.
pub(super) async fn cdp_url_by_address(websocket_url: &str) -> Result<String, String> {
    let endpoint = display_origin(websocket_url);
    let mut url = Url::parse(websocket_url)
        .map_err(|error| format!("invalid Chrome WebSocket URL at {endpoint}: {error}"))?;
    let (Some(host), Some(port)) = (url.domain(), url.port_or_known_default()) else {
        return Ok(websocket_url.to_string());
    };
    if url.scheme() != "ws" || is_loopback_host(host) {
        return Ok(websocket_url.to_string());
    }
    let address = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect((host, port)))
        .await
        .map_err(|_| format!("timed out connecting to Chrome at {endpoint}"))?
        .and_then(|stream| stream.peer_addr())
        .map_err(|error| format!("failed to connect to Chrome at {endpoint}: {error}"))?;
    url.set_ip_host(address.ip())
        .map_err(|()| format!("invalid Chrome WebSocket URL at {endpoint}"))?;
    Ok(url.to_string())
}

/// Open the CDP WebSocket after checking its origin, attaching the configured
/// bearer token only when the socket has the exact configured origin.
pub async fn connect_cdp_websocket(
    remote_url: &str,
    websocket_url: &str,
) -> Result<WebSocketStream<MaybeTlsStream<TcpStream>>, String> {
    check_cdp_websocket_origin(remote_url, websocket_url)?;
    let endpoint = display_origin(websocket_url);
    let token = chrome_bearer_token();
    let dialed = match token {
        Some(_) => websocket_url.to_string(),
        None => cdp_url_by_address(websocket_url).await?,
    };
    let mut request = dialed
        .into_client_request()
        .map_err(|error| format!("invalid Chrome WebSocket URL at {endpoint}: {error}"))?;
    if let Some(token) = token {
        let header = cdp_websocket_bearer_header(remote_url, websocket_url, &token)
            .ok_or("authenticated Chrome WebSocket origin or bearer token is invalid")?;
        request
            .headers_mut()
            .insert(reqwest::header::AUTHORIZATION, header);
    }
    let (stream, _) = tokio::time::timeout(
        CDP_CONNECT_TIMEOUT,
        tokio_tungstenite::connect_async(request),
    )
    .await
    .map_err(|_| format!("timeout connecting to Chrome at {endpoint}"))?
    .map_err(|error| format!("failed to connect to Chrome at {endpoint}: {error}"))?;
    Ok(stream)
}

/// Build a bearer authorization header for a CDP WebSocket handshake only when
/// the discovered socket has the same origin as the configured Chrome URL.
///
/// HTTP and WS are equivalent transport pairs, as are HTTPS and WSS. Host and
/// effective port must match exactly so discovery cannot redirect credentials
/// to another host, port, downgraded connection, or a rewritten loopback URL.
pub fn cdp_websocket_bearer_header(
    remote_url: &str,
    websocket_url: &str,
    token: &str,
) -> Option<reqwest::header::HeaderValue> {
    if token.is_empty() {
        return None;
    }
    if !cdp_websocket_origin_is_authorized(remote_url, websocket_url) {
        return None;
    }
    let remote = Url::parse(remote_url).ok()?;
    let websocket = Url::parse(websocket_url).ok()?;
    if !remote.username().is_empty()
        || remote.password().is_some()
        || !websocket.username().is_empty()
        || websocket.password().is_some()
    {
        return None;
    }
    let expected_ws_scheme = match remote.scheme() {
        "http" | "ws" => "ws",
        "https" | "wss" => "wss",
        _ => return None,
    };
    if websocket.scheme() != expected_ws_scheme
        || remote.host_str() != websocket.host_str()
        || remote.port_or_known_default() != websocket.port_or_known_default()
    {
        return None;
    }
    let mut header = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}")).ok()?;
    header.set_sensitive(true);
    Some(header)
}

/// Return a CDP URL that Spider can connect to while preserving bearer
/// authentication on the upstream WebSocket handshake.
///
/// Spider's Chrome client accepts only a URL, so it cannot attach the bearer
/// header required by authenticated CDP gateways. For those endpoints this
/// starts a bounded loopback WebSocket relay with an unguessable path. The
/// relay validates that path and injects the bearer header only into the
/// configured endpoint's exact-origin upstream handshake. The token is never
/// placed in a URL, child-process environment, or log message.
#[allow(clippy::result_large_err)] // tungstenite's handshake callback fixes this Result error type.
pub async fn cdp_spider_connection_url(
    remote_url: &str,
    websocket_url: &str,
    bearer_token: Option<&str>,
) -> Result<String, String> {
    check_cdp_websocket_origin(remote_url, websocket_url)?;
    let Some(token) = bearer_token.filter(|token| !token.is_empty()) else {
        return cdp_url_by_address(websocket_url).await;
    };
    let authorization = cdp_websocket_bearer_header(remote_url, websocket_url, token)
        .ok_or_else(|| "authenticated Chrome discovery returned a different origin".to_string())?;
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(|error| format!("failed to bind authenticated Chrome relay: {error}"))?;
    let address = listener
        .local_addr()
        .map_err(|error| format!("failed to inspect authenticated Chrome relay: {error}"))?;
    let relay_path = format!("/{}", uuid::Uuid::new_v4());
    let expected_path = relay_path.clone();
    let upstream_url = websocket_url.to_string();

    tokio::spawn(async move {
        let expires_at = tokio::time::Instant::now() + SPIDER_CDP_RELAY_IDLE_TIMEOUT;
        for _ in 0..SPIDER_CDP_RELAY_MAX_CONNECTIONS {
            let accepted = tokio::time::timeout_at(expires_at, listener.accept()).await;
            let Ok(Ok((stream, _))) = accepted else {
                break;
            };
            let expected_path = expected_path.clone();
            let callback = move |request: &Request, response: Response| {
                if request.uri().path() == expected_path {
                    Ok(response)
                } else {
                    let mut rejection = ErrorResponse::new(Some("forbidden".to_string()));
                    *rejection.status_mut() = reqwest::StatusCode::FORBIDDEN;
                    Err(rejection)
                }
            };
            let handshake_deadline = std::cmp::min(
                expires_at,
                tokio::time::Instant::now() + SPIDER_CDP_RELAY_HANDSHAKE_TIMEOUT,
            );
            let downstream = tokio::time::timeout_at(
                handshake_deadline,
                tokio_tungstenite::accept_hdr_async(stream, callback),
            )
            .await;
            let Ok(Ok(downstream)) = downstream else {
                continue;
            };
            let Ok(mut upstream_request) = upstream_url.as_str().into_client_request() else {
                break;
            };
            upstream_request
                .headers_mut()
                .insert(reqwest::header::AUTHORIZATION, authorization.clone());
            let connect_deadline = std::cmp::min(
                expires_at,
                tokio::time::Instant::now() + SPIDER_CDP_RELAY_HANDSHAKE_TIMEOUT,
            );
            let upstream = tokio::time::timeout_at(
                connect_deadline,
                tokio_tungstenite::connect_async(upstream_request),
            )
            .await;
            let Ok(Ok((upstream, _))) = upstream else {
                continue;
            };

            // One Spider browser session owns this relay. Stop accepting new
            // connections as soon as that session is established so the
            // bearer credential and listener do not outlive it.
            drop(listener);
            relay_websocket_messages(downstream, upstream).await;
            return;
        }
    });

    Ok(format!("ws://{address}{relay_path}"))
}

async fn relay_websocket_messages<S>(
    downstream: WebSocketStream<TcpStream>,
    upstream: WebSocketStream<S>,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (mut downstream_tx, mut downstream_rx) = downstream.split();
    let (mut upstream_tx, mut upstream_rx) = upstream.split();
    tokio::select! {
        _ = async {
            while let Some(Ok(message)) = downstream_rx.next().await {
                if upstream_tx.send(message).await.is_err() {
                    break;
                }
            }
        } => {}
        _ = async {
            while let Some(Ok(message)) = upstream_rx.next().await {
                if downstream_tx.send(message).await.is_err() {
                    break;
                }
            }
        } => {}
    }
}

/// Build the CDP `/json/version` discovery URL from a Chrome remote URL.
///
/// Handles `ws://` / `wss://` -> `http://` / `https://` conversion (reqwest cannot
/// make requests to `ws://` scheme URLs) and appends `/json/version` when the path
/// is absent or root.  Returns `None` if the URL cannot be parsed or uses an
/// unsupported scheme (`ftp://`, `file://`, etc.).
///
/// # Safety (SSRF)
///
/// This function performs **no SSRF validation** on the input URL. It trusts
/// that `remote_url` originates from a trusted configuration source (e.g.
/// `AXON_CHROME_REMOTE_URL` environment variable). Do **not** pass
/// user-controlled or untrusted URLs without first validating them through
/// [`super::ssrf::validate_url`].
pub fn cdp_discovery_url(remote_url: &str) -> Option<String> {
    let parsed = Url::parse(remote_url).ok()?;
    let http_scheme = match parsed.scheme() {
        "ws" | "http" => "http",
        "wss" | "https" => "https",
        _ => return None,
    };
    let host = parsed.host_str()?;
    let port = parsed.port_or_known_default()?;
    let path = parsed.path();
    let path = if path == "/" || path.is_empty() {
        "/json/version"
    } else {
        path
    };
    Some(format!("{http_scheme}://{host}:{port}{path}"))
}
