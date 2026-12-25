use super::*;
use crate::web::options::exclude_hosts;
use crate::web_engine::engine::url_utils::sanitize_url_for_reporting;

pub(crate) const EXCLUDED_HOST: &str = "web.fetch.excluded_host";
/// Request metadata key: return a checked redirect, with its target in the
/// redirect chain, instead of following it.
pub(crate) const ONE_HOP: &str = "one_redirect_hop";

/// Why `url` must not be requested, when its host or a parent domain is in
/// `hosts`.
pub(crate) fn excluded_host(url: &str, hosts: &[String]) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?.trim_end_matches('.');
    hosts
        .iter()
        .any(|name| {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            host.strip_suffix(name.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
        .then(|| {
            format!(
                "did not contact excluded host {host} at {}",
                sanitize_url_for_reporting(url)
            )
        })
}

impl HttpFetchProvider {
    pub(super) async fn fetch_redirected(&self, request: FetchRequest) -> Result<FetchedResource> {
        let (response, chain) = self.follow_redirects(&request).await?;
        let status = response.status();
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            self.record_rate_limited().await;
            return Err(self
                .error("fetch.rate_limited", "provider returned HTTP 429")
                .with_context("status", "429"));
        }
        if status.is_server_error() {
            self.record_fatal().await;
            return Err(self
                .error(
                    "fetch.server_error",
                    format!("provider returned HTTP {}", status.as_u16()),
                )
                .with_context("status", status.as_str()));
        }
        self.finish_success(request, response, status, chain).await
    }

    async fn follow_redirects(
        &self,
        request: &FetchRequest,
    ) -> Result<(reqwest::Response, Vec<String>)> {
        let original = reqwest::Url::parse(&request.uri)
            .map_err(|error| self.error("fetch.invalid_uri", error.to_string()))?;
        let credentialed = request_carries_credentials(request)
            || !original.username().is_empty()
            || original.password().is_some();
        let client = self.build_client()?;
        let mut url = original.clone();
        let mut method = self.method(&request.method)?;
        let mut body = request
            .body
            .as_ref()
            .map(|body| self.encode_body(body))
            .transpose()?;
        let mut chain = Vec::new();
        let mut drop_entity_headers = false;
        let excluded = exclude_hosts(&request.metadata);
        loop {
            if let Some(reason) = excluded_host(url.as_str(), &excluded) {
                return Err(self.error(EXCLUDED_HOST, reason));
            }
            validate_url(url.as_str())
                .map_err(|error| self.error("fetch.invalid_uri", error.to_string()))?;
            let mut outgoing = client.request(method.clone(), url.clone());
            for header in &request.headers.headers {
                if drop_entity_headers
                    && [
                        "content-length",
                        "content-type",
                        "content-encoding",
                        "transfer-encoding",
                    ]
                    .iter()
                    .any(|name| header.name.eq_ignore_ascii_case(name))
                {
                    continue;
                }
                outgoing = outgoing.header(&header.name, &header.value);
            }
            if let Some(body) = &body {
                outgoing = outgoing.body(body.clone());
            }
            let response = match outgoing.send().await {
                Ok(response) => response,
                Err(error) => return Err(self.transport_error(error).await),
            };
            if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                return Ok((response, chain));
            }
            let Some(location) = response.headers().get(reqwest::header::LOCATION) else {
                return Ok((response, chain));
            };
            let next = location
                .to_str()
                .ok()
                .and_then(|value| url.join(value).ok())
                .ok_or_else(|| self.error("fetch.transport", "invalid redirect location"))?;
            validate_url(next.as_str())
                .map_err(|error| self.error("fetch.invalid_uri", error.to_string()))?;
            // Preserve the previous policy's bound (previous includes the
            // original request), as well as its conservative credential rule.
            if chain.len() + 1 >= MAX_REDIRECTS {
                return Err(self.error("fetch.transport", "too many redirects"));
            }
            if credentialed && !redirect_can_forward_credentials(&original, &next) {
                return Err(self.error(
                    "fetch.transport",
                    "refusing to follow a credentialed redirect across an origin boundary",
                ));
            }
            let discard_body = response.status().as_u16() == 303
                || (matches!(response.status().as_u16(), 301 | 302) && method == Method::POST);
            if discard_body {
                if method != Method::HEAD {
                    method = Method::GET;
                }
                body = None;
                drop_entity_headers = true;
            }
            chain.push(next.to_string());
            if request.metadata.contains_key(ONE_HOP) {
                return Ok((response, chain));
            }
            url = next;
        }
    }
}
