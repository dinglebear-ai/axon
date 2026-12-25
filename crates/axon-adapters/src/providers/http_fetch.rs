//! `HttpFetchProvider` — a real, reqwest-backed [`FetchProvider`].
//!
//! Design choice (Wave 1a of issue #298): this fetches the *raw* response body
//! (text or, for non-UTF-8 payloads, base64 bytes) rather than routing through
//! the in-crate `web_engine`'s Spider/markdown pipeline. [`FetchedResource`]
//! carries a raw [`ContentRef`], not markdown — the DTO's shape is "relay
//! whatever the origin sent", the same job a `curl`/reqwest transport does.
//! Rendering HTML into markdown is
//! [`crate::providers::chrome_render::ChromeRenderProvider`]'s job. Building
//! on plain reqwest (already an axon-core transitive dependency, not a new
//! one) is the smallest surface that produces a correct [`FetchedResource`] —
//! pulling in `web_engine`'s Spider `Website` machinery here would mean
//! constructing a full `Config` and a single-page crawl just to issue one
//! GET.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_trait::async_trait;
use axon_api::source::*;
use axon_core::http::{axon_ua, build_ssrf_guarded_client_builder, validate_url};
use axon_error::ErrorStage;
use axon_observe::reservation::{ProviderReservationConfig, ProviderReservationManager};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::Method;

use crate::boundary::{FetchProvider, Result};
use crate::web::{binary::uri_has_pdf_path, pdf::is_pdf_type};
use crate::web_engine::engine::url_utils::{describe_error, is_retryable_transport_error};

pub(crate) mod redirects;

pub const HTTP_FETCH_PROVIDER_ID: &str = "http_fetch";
const PROVIDER_ID: &str = HTTP_FETCH_PROVIDER_ID;

/// Header names whose value is replaced with a fixed marker in the
/// [`RedactedHeaders`] attached to a [`FetchedResource`]. Case-insensitive.
const SENSITIVE_RESPONSE_HEADERS: &[&str] = &[
    "authorization",
    "set-cookie",
    "cookie",
    "proxy-authorization",
    "www-authenticate",
];

/// Total redirect hops the provider will follow before giving up — matches
/// `web_engine::scrape`'s `build_scrape_fallback_client` limit.
pub(crate) const MAX_REDIRECTS: usize = 10;

/// Self-tracked health/cooldown capacity — sized generously, purely to fold
/// live outcomes into `capabilities()`, not to gate concurrency.
const HEALTH_TRACKER_CAPACITY: u32 = 1_000_000;

/// A single retryable failure (e.g. one timeout) reports `Degraded`; a second
/// consecutive one escalates to `Cooling`. A rate-limited (429) response is
/// treated as an immediately-severe signal and recorded as two strikes (see
/// [`HttpFetchProvider::record_rate_limited`]) so it reaches `Cooling` with a
/// `cooldown_until` on the very first occurrence, rather than requiring two
/// consecutive 429s.
const HEALTH_TRACKER_COOLDOWN_AFTER_FAILURES: u32 = 2;
const HEALTH_TRACKER_COOLDOWN_SECS: u64 = 30;
const DEFAULT_MAX_RESPONSE_BYTES: u64 = 64 * 1024 * 1024;
const PDF_MAGIC: &[u8] = b"%PDF-";
/// PDFs are often far larger than web pages, so the configured page size cap
/// is raised to at least this value for them.
const MIN_PDF_LIMIT_BYTES: u64 = 25 * 1024 * 1024;
/// Only for `.pdf` addresses: the timeout starts before the response is known.
const MIN_PDF_TIMEOUT: Duration = Duration::from_secs(120);

fn redirect_can_forward_credentials(original: &reqwest::Url, next: &reqwest::Url) -> bool {
    original.scheme() == next.scheme()
        && original.host_str() == next.host_str()
        && original.port_or_known_default() == next.port_or_known_default()
        && !(original.scheme() == "https" && next.scheme() != "https")
}

fn request_carries_credentials(request: &FetchRequest) -> bool {
    !request.credential_refs.is_empty() || !request.headers.headers.is_empty()
}

#[derive(Debug, Clone)]
pub struct HttpFetchConfig {
    pub timeout: Duration,
    pub max_bytes: Option<u64>,
    pub user_agent: Option<String>,
}

impl Default for HttpFetchConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            max_bytes: Some(DEFAULT_MAX_RESPONSE_BYTES),
            user_agent: None,
        }
    }
}

fn content_type_requires_binary(content_type: &str) -> bool {
    let mime = content_type
        .split(';')
        .next()
        .unwrap_or(content_type)
        .trim()
        .to_ascii_lowercase();
    matches!(
        mime.as_str(),
        "application/pdf" | "application/zip" | "application/octet-stream"
    ) || (mime.starts_with("image/") && mime != "image/svg+xml")
        || mime.starts_with("audio/")
        || mime.starts_with("video/")
        || mime.starts_with("font/")
}

#[derive(Debug, Clone)]
pub struct HttpFetchProvider {
    config: HttpFetchConfig,
    health: ProviderReservationManager,
    client: Arc<OnceLock<std::result::Result<reqwest::Client, String>>>,
}

impl HttpFetchProvider {
    pub fn new(config: HttpFetchConfig) -> Self {
        let health = ProviderReservationManager::new(ProviderReservationConfig {
            provider_id: ProviderId::new(PROVIDER_ID),
            provider_kind: ProviderKind::Fetch,
            capacity: HEALTH_TRACKER_CAPACITY,
            interactive_reserve: 0,
            cooldown_after_failures: HEALTH_TRACKER_COOLDOWN_AFTER_FAILURES,
            cooldown_secs: HEALTH_TRACKER_COOLDOWN_SECS,
        });
        Self {
            config,
            health,
            client: Arc::new(OnceLock::new()),
        }
    }

    pub fn config(&self) -> &HttpFetchConfig {
        &self.config
    }

    fn effective_max_bytes(&self, request: &FetchRequest, is_pdf: bool) -> u64 {
        let configured = self.config.max_bytes.unwrap_or(DEFAULT_MAX_RESPONSE_BYTES);
        let default = if is_pdf {
            configured.max(MIN_PDF_LIMIT_BYTES)
        } else {
            configured
        };
        request
            .max_bytes
            .unwrap_or(default)
            .min(DEFAULT_MAX_RESPONSE_BYTES)
    }

    fn check_size(&self, request: &FetchRequest, is_pdf: bool, length: u64) -> Result<()> {
        let max_bytes = self.effective_max_bytes(request, is_pdf);
        if length <= max_bytes {
            return Ok(());
        }
        Err(self.error(
            "fetch.response_too_large",
            format!("response body of at least {length} bytes exceeds max_bytes {max_bytes}"),
        ))
    }

    fn error(&self, code: &str, message: impl Into<String>) -> ApiError {
        ApiError::new(code, ErrorStage::Fetching, message.into()).with_provider_id(PROVIDER_ID)
    }

    fn retryable_error(&self, code: &str, message: impl Into<String>) -> ApiError {
        let mut error = self.error(code, message);
        error.retryable = true;
        error
    }

    /// Share connections and the guarded connect-time DNS resolver. Redirect
    /// history and credential policy are request-local in the explicit hop loop.
    fn build_client(&self) -> std::result::Result<reqwest::Client, ApiError> {
        self.client
            .get_or_init(|| {
                build_ssrf_guarded_client_builder(None)
                    .user_agent(self.config.user_agent.as_deref().unwrap_or(axon_ua()))
                    .redirect(reqwest::redirect::Policy::none())
                    .build()
                    .map_err(|error| error.to_string())
            })
            .as_ref()
            .cloned()
            .map_err(|error| self.error("fetch.client_init", error.clone()))
    }

    fn method(&self, raw: &str) -> std::result::Result<Method, ApiError> {
        if raw.trim().is_empty() {
            return Ok(Method::GET);
        }
        Method::from_bytes(raw.as_bytes())
            .map_err(|_| self.error("fetch.invalid_method", format!("invalid HTTP method {raw}")))
    }

    /// Encode a request-side [`ContentRef`] into raw bytes. Only inline
    /// payloads are supported in Wave 1a — `Artifact`/`External` bodies need a
    /// store/fetch round-trip this provider does not yet perform.
    fn encode_body(&self, body: &ContentRef) -> std::result::Result<Vec<u8>, ApiError> {
        match body {
            ContentRef::InlineText { text } => Ok(text.clone().into_bytes()),
            ContentRef::InlineBytes { bytes_base64, .. } => BASE64_STANDARD
                .decode(bytes_base64)
                .map_err(|err| self.error("fetch.invalid_body", err.to_string())),
            ContentRef::Artifact { .. } | ContentRef::External { .. } => Err(self.error(
                "fetch.body_source_unsupported",
                "artifact/external request bodies are not yet supported",
            )),
        }
    }

    fn redact_headers(&self, headers: &reqwest::header::HeaderMap) -> RedactedHeaders {
        let redacted = headers
            .iter()
            .map(|(name, value)| {
                let name = name.as_str().to_string();
                let sensitive = SENSITIVE_RESPONSE_HEADERS
                    .iter()
                    .any(|candidate| candidate.eq_ignore_ascii_case(&name));
                let value = if sensitive {
                    "[redacted]".to_string()
                } else {
                    value.to_str().unwrap_or("[non-utf8]").to_string()
                };
                RedactedHeader {
                    name,
                    value,
                    redacted: sensitive,
                }
            })
            .collect();
        RedactedHeaders { headers: redacted }
    }

    /// Decode a response body into a [`ContentRef`]. Binary media types stay
    /// `InlineBytes` even when their byte sequence happens to be valid UTF-8;
    /// textual media types use `InlineText` when decoding succeeds.
    fn decode_body(&self, bytes: &[u8], content_type: Option<&str>) -> ContentRef {
        if content_type.is_some_and(content_type_requires_binary) {
            return ContentRef::InlineBytes {
                bytes_base64: BASE64_STANDARD.encode(bytes),
                mime_type: content_type
                    .unwrap_or("application/octet-stream")
                    .to_string(),
            };
        }
        match std::str::from_utf8(bytes) {
            Ok(text) => ContentRef::InlineText {
                text: text.to_string(),
            },
            Err(_) => ContentRef::InlineBytes {
                bytes_base64: BASE64_STANDARD.encode(bytes),
                mime_type: content_type
                    .unwrap_or("application/octet-stream")
                    .to_string(),
            },
        }
    }

    async fn record_timeout(&self) {
        self.health.record_failure("provider.timeout", true).await;
    }

    /// 429 is a maximal-severity signal: recorded as two strikes so the
    /// cooldown-after-2 threshold trips on the very first rate-limited
    /// response instead of requiring a second consecutive one. See the
    /// `HEALTH_TRACKER_COOLDOWN_AFTER_FAILURES` doc comment.
    async fn record_rate_limited(&self) {
        for _ in 0..HEALTH_TRACKER_COOLDOWN_AFTER_FAILURES {
            self.health
                .record_failure("provider.rate_limited", true)
                .await;
        }
    }

    async fn record_fatal(&self) {
        self.health.record_failure("provider.fatal", false).await;
    }

    async fn transport_error(&self, error: reqwest::Error) -> ApiError {
        if error.is_timeout() {
            self.record_timeout().await;
            return self.retryable_error("fetch.timeout", describe_error(&error));
        }
        self.record_fatal().await;
        let mut failure = self.error("fetch.transport", describe_error(&error));
        failure.retryable = is_retryable_transport_error(&error);
        failure
    }

    /// Finalizes a non-error (not 429/5xx) HTTP response into a
    /// [`FetchedResource`]: extracts headers/etag, reads and size-caps the
    /// body, then records success. Split out of `fetch()` to keep that
    /// function under the monolith function-length warning.
    async fn finish_success(
        &self,
        request: FetchRequest,
        response: reqwest::Response,
        status: reqwest::StatusCode,
        redirect_chain: Vec<String>,
    ) -> Result<FetchedResource> {
        let final_uri = response.url().to_string();
        let etag = response
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let headers = self.redact_headers(response.headers());

        let mut is_pdf = uri_has_pdf_path(&request.uri)
            || uri_has_pdf_path(&final_uri)
            || content_type.as_deref().is_some_and(is_pdf_type);
        let declared_length = response.content_length().unwrap_or(0);
        self.check_size(&request, true, declared_length)?;
        let initial_capacity = declared_length.min(1024 * 1024) as usize;
        let mut bytes = Vec::with_capacity(initial_capacity);
        let mut body = response.bytes_stream();
        while let Some(chunk) = body.next().await {
            let chunk = chunk
                .map_err(|err| self.retryable_error("fetch.body_read", describe_error(&err)))?;
            bytes.extend_from_slice(&chunk);
            is_pdf = is_pdf || bytes.starts_with(PDF_MAGIC);
            // Until the first bytes show the type, only what arrived counts.
            let length = if bytes.len() < PDF_MAGIC.len() {
                bytes.len() as u64
            } else {
                declared_length.max(bytes.len() as u64)
            };
            self.check_size(&request, is_pdf, length)?;
        }

        self.health.record_success().await;
        Ok(FetchedResource {
            uri: request.uri,
            final_uri,
            status: status.as_u16(),
            content: self.decode_body(&bytes, content_type.as_deref()),
            headers,
            fetched_at: Timestamp::from(Utc::now()),
            etag,
            redirect_chain,
            bytes: Some(bytes.len() as u64),
            metadata: request.metadata,
        })
    }
}

#[async_trait]
impl FetchProvider for HttpFetchProvider {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchedResource> {
        validate_url(&request.uri)
            .map_err(|err| self.error("fetch.invalid_uri", err.to_string()))?;

        let timeout = match request.timeout_ms {
            Some(millis) => Duration::from_millis(millis),
            None if uri_has_pdf_path(&request.uri) => self.config.timeout.max(MIN_PDF_TIMEOUT),
            None => self.config.timeout,
        };
        match tokio::time::timeout(timeout, self.fetch_redirected(request)).await {
            Ok(result) => result,
            Err(_) => {
                self.record_timeout().await;
                Err(self.retryable_error("fetch.timeout", "request timed out"))
            }
        }
    }

    /// Reports the provider's **live** health/cooldown, folded in from every
    /// [`fetch`](Self::fetch) call's outcome — mirrors
    /// `axon-embedding`'s `TeiEmbeddingProvider::capabilities`.
    async fn capabilities(&self) -> Result<ProviderCapability> {
        let health = self.health.health().await;
        let cooldown_until = self.health.cooldown_until().await;
        let last_error = self
            .health
            .cooling_snapshot()
            .await
            .map(|cooling| self.error("provider.cooling", cooling.reason));
        Ok(ProviderCapability {
            provider_id: ProviderId::new(PROVIDER_ID),
            provider_kind: ProviderKind::Fetch,
            implementation: "reqwest".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            health,
            limits: ProviderLimits {
                timeout_ms: Some(self.config.timeout.as_millis() as u64),
                max_input_bytes: self.config.max_bytes,
                ..ProviderLimits::default()
            },
            features: vec!["http".to_string(), "https".to_string()],
            cooldown_until,
            last_error,
            reservation_policy: ReservationPolicy {
                supports_reservations: true,
                queue_policy: QueuePolicy::Fifo,
                interactive_reserve: 0,
                cooldown_after_failures: HEALTH_TRACKER_COOLDOWN_AFTER_FAILURES,
                cooldown_secs: HEALTH_TRACKER_COOLDOWN_SECS,
                retry_backoff_ms: None,
            },
            reservation_state: super::single_slot_reservation_state(health),
            cost_class: ProviderCostClass::Internal,
            degraded_modes: Vec::new(),
            fake_overrides_supported: false,
            embedding: None,
            llm: None,
            vector_store: None,
            fetch: Some(FetchProviderCapability {
                schemes: vec!["http".to_string(), "https".to_string()],
                redirect_policy: RedirectPolicy::Any,
                header_policy: HeaderPolicy::RedactedPassthrough,
            }),
            render: None,
            credential: None,
        })
    }
}

#[cfg(test)]
#[path = "http_fetch_tests.rs"]
mod tests;
