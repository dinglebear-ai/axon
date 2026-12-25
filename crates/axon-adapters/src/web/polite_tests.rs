use httpmock::prelude::*;
use serde_json::json;

use super::*;
use crate::SourceAdapter;
use crate::boundary::FakeAdapterProviders;
use crate::providers::http_fetch::{HttpFetchConfig, HttpFetchProvider};
use crate::web::WebSourceAdapter;
use crate::web_tests::{manifest_diff, web_plan};

/// A site that records when each request started and finished.
#[derive(Default)]
struct Site {
    robots: Option<&'static str>,
    robots_down: bool,
    visits: Mutex<Vec<(String, Instant, Instant)>>,
}

impl Site {
    fn paths(&self) -> Vec<String> {
        let visits = self.visits.lock().unwrap();
        visits.iter().map(|(uri, ..)| uri.clone()).collect()
    }

    /// Shortest pause between one request ending and the next starting, or
    /// `None` when two requests overlapped.
    fn shortest_pause(&self) -> Option<Duration> {
        let mut visits = self.visits.lock().unwrap().clone();
        visits.sort_by_key(|(_, start, _)| *start);
        visits
            .windows(2)
            .map(|pair| pair[1].1.checked_duration_since(pair[0].2))
            .min()
            .expect("at least two visits")
    }
}

#[async_trait]
impl FetchProvider for Site {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchedResource> {
        let uri = request.uri.clone();
        let started = Instant::now();
        tokio::time::sleep(Duration::from_millis(20)).await;
        let ended = Instant::now();
        self.visits
            .lock()
            .unwrap()
            .push((uri.clone(), started, ended));
        let robots = uri.ends_with("/robots.txt");
        if robots && self.robots_down {
            return Err(ApiError::new(
                "fetch.server_error",
                ErrorStage::Fetching,
                "provider returned HTTP 503",
            ));
        }
        let text = if robots {
            self.robots.unwrap_or_default()
        } else {
            "page"
        };
        let mut page = FakeAdapterProviders::new()
            .with_fetch_text(text)
            .fetch(request)
            .await?;
        if robots && self.robots.is_none() {
            page.status = 404;
        }
        Ok(page)
    }

    async fn capabilities(&self) -> Result<ProviderCapability> {
        FetchProvider::capabilities(&FakeAdapterProviders::new()).await
    }
}

fn plan(source: &str, options: &[(&str, serde_json::Value)]) -> SourcePlan {
    let mut plan = web_plan(source, SourceScope::Site);
    let values = &mut plan.route.validated_options.values;
    values.insert("render_mode".into(), json!("http"));
    for (key, value) in options {
        values.insert((*key).into(), value.clone());
    }
    plan
}

fn pages(plan: &SourcePlan, urls: &[String]) -> SourceManifestDiff {
    let items = urls
        .iter()
        .map(|url| {
            let web = crate::web::url_parts::WebUrlParts::parse(url).unwrap();
            crate::web::manifest_items::web_manifest_item(plan, &web, None, None, None)
        })
        .collect();
    manifest_diff(plan, items)
}

fn site_adapter(site: &Arc<Site>) -> WebSourceAdapter {
    WebSourceAdapter::new(site.clone(), Arc::new(FakeAdapterProviders::new()))
}

fn example(paths: &[&str]) -> Vec<String> {
    paths
        .iter()
        .map(|path| format!("https://example.test{path}"))
        .collect()
}

fn codes(acquisition: &SourceAcquisition) -> Vec<String> {
    acquisition
        .header
        .warnings
        .iter()
        .map(|warning| warning.code.clone())
        .collect()
}

#[tokio::test]
async fn robots_rules_and_crawl_delay_apply_to_a_page_list() {
    let site = Arc::new(Site {
        robots: Some(
            "User-agent: BadBot\nDisallow: /\n\nUser-agent: *\nCrawl-delay: 0.1\n\
             Disallow: /private\nAllow: /private/open\n",
        ),
        ..Site::default()
    });
    let plan = plan("https://example.test/", &[("respect_robots", json!(true))]);
    let urls = example(&["/a", "/private-list", "/private/open", "/b"]);

    let acquired = site_adapter(&site)
        .acquire(&plan, &pages(&plan, &urls))
        .await
        .unwrap();

    assert_eq!(
        site.paths(),
        example(&["/robots.txt", "/a", "/private/open", "/b"])
    );
    assert_eq!(acquired.fetched_items.len(), 3);
    assert_eq!(codes(&acquired), ["web.robots.disallowed"]);
    assert!(site.shortest_pause().expect("no overlap") >= Duration::from_millis(100));
}

#[tokio::test]
async fn robots_rules_apply_to_discovery() {
    let site = Arc::new(Site {
        robots: Some("User-agent: *\nDisallow: /\n"),
        ..Site::default()
    });
    let plan = plan("https://example.test/", &[("respect_robots", json!(true))]);

    let _ = site_adapter(&site).discover(&plan).await;

    assert!(
        site.paths().iter().all(|uri| uri.ends_with("/robots.txt")),
        "{:?}",
        site.paths()
    );
}

#[tokio::test]
async fn an_unreadable_robots_file_means_do_not_crawl() {
    let site = Arc::new(Site {
        robots_down: true,
        ..Site::default()
    });
    let plan = plan("https://example.test/", &[("respect_robots", json!(true))]);

    let acquired = site_adapter(&site)
        .acquire(&plan, &pages(&plan, &example(&["/a"])))
        .await
        .unwrap();

    assert_eq!(site.paths(), example(&["/robots.txt"]));
    assert_eq!(codes(&acquired), ["web.robots.unavailable"]);
}

#[tokio::test]
async fn delay_ms_spaces_requests_across_waves_and_jobs_on_one_host() {
    let site = Arc::new(Site::default());
    let adapter = site_adapter(&site);
    let first = plan("https://example.test/", &[("delay_ms", json!(50))]);
    let mut second = first.clone();
    second.job_id = JobId::new(uuid::Uuid::new_v4());
    let (left, right) = (
        pages(&first, &example(&["/a", "/b"])),
        pages(&second, &example(&["/c", "/d"])),
    );

    let (left, right) = tokio::join!(
        adapter.acquire(&first, &left),
        adapter.acquire(&second, &right)
    );

    assert_eq!(left.unwrap().fetched_items.len(), 2);
    assert_eq!(right.unwrap().fetched_items.len(), 2);
    assert!(site.shortest_pause().expect("no overlap") >= Duration::from_millis(50));
    assert_eq!(site.paths().len(), 4, "robots.txt is not read unasked");
}

#[tokio::test]
async fn different_hosts_and_default_crawls_still_run_in_parallel() {
    let site = Arc::new(Site::default());
    let adapter = site_adapter(&site);
    let polite = plan("https://one.test/", &[("delay_ms", json!(50))]);
    let hosts = ["https://one.test/a".into(), "https://two.test/a".into()];
    adapter
        .acquire(&polite, &pages(&polite, &hosts))
        .await
        .unwrap();
    assert_eq!(
        site.shortest_pause(),
        None,
        "hosts do not wait on each other"
    );

    let site = Arc::new(Site::default());
    let default = plan("https://example.test/", &[]);
    site_adapter(&site)
        .acquire(&default, &pages(&default, &example(&["/a", "/b"])))
        .await
        .unwrap();
    assert_eq!(site.shortest_pause(), None, "the default is unchanged");
}

/// Read `/ok`, two pages that answer `status`, then `/after`, over real HTTP.
/// Returns the acquisition and how often each of the last three was requested.
async fn read_refusing_site(status: u16, urls: &[&str]) -> (SourceAcquisition, usize, usize) {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let server = MockServer::start_async().await;
    let refused = server
        .mock_async(|when, then| {
            when.path_includes("/refused");
            then.status(status);
        })
        .await;
    let after = server
        .mock_async(|when, then| {
            when.path("/after");
            then.status(200).body("after");
        })
        .await;
    server
        .mock_async(|when, then| {
            when.path("/ok");
            then.status(200).body("ok");
        })
        .await;
    let adapter = WebSourceAdapter::new(
        Arc::new(HttpFetchProvider::new(HttpFetchConfig::default())),
        Arc::new(FakeAdapterProviders::new()),
    );
    let plan = plan(&server.url("/"), &[("respect_robots", json!(true))]);
    let urls: Vec<String> = urls.iter().map(|path| server.url(*path)).collect();
    let acquired = adapter.acquire(&plan, &pages(&plan, &urls)).await.unwrap();
    (
        acquired,
        refused.calls_async().await,
        after.calls_async().await,
    )
}

#[tokio::test]
async fn a_429_stops_the_site_and_keeps_pages_already_read() {
    let (acquired, refused, after) =
        read_refusing_site(429, &["/ok", "/refused/1", "/refused/2", "/after"]).await;

    assert_eq!((refused, after), (1, 0));
    assert_eq!(acquired.fetched_items.len(), 1);
    assert_eq!(codes(&acquired), ["web.site.refused"; 3]);
    let warning = &acquired.header.warnings[0];
    assert!(warning.message.contains("HTTP 429"), "{}", warning.message);
    assert!(!warning.retryable);
}

#[tokio::test]
async fn a_second_403_stops_the_site_but_the_first_does_not() {
    let (acquired, refused, after) =
        read_refusing_site(403, &["/refused/1", "/ok", "/refused/2", "/after"]).await;

    assert_eq!((refused, after), (2, 0));
    assert_eq!(acquired.fetched_items.len(), 1);
    assert_eq!(
        codes(&acquired),
        [
            "web.fetch.error_status",
            "web.site.refused",
            "web.site.refused"
        ]
    );
}

#[tokio::test]
async fn auto_switch_does_not_send_chrome_to_a_page_that_refused_http() {
    struct Refusing(u64, std::sync::atomic::AtomicUsize);
    #[async_trait]
    impl RenderProvider for Refusing {
        async fn render(&self, request: RenderRequest) -> Result<RenderedResource> {
            self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            assert_eq!(request.metadata.get("fetch_retries"), Some(&json!(0)));
            let mut page = FakeAdapterProviders::new().render(request).await?;
            page.metadata.insert("web_status".into(), json!(self.0));
            Ok(page)
        }
        async fn capabilities(&self) -> Result<ProviderCapability> {
            RenderProvider::capabilities(&FakeAdapterProviders::new()).await
        }
    }
    for (status, code) in [(429, "web.site.refused"), (403, "web.fetch.error_status")] {
        let render = Arc::new(Refusing(status, Default::default()));
        let adapter = WebSourceAdapter::new(Arc::new(Site::default()), render.clone());
        let plan = plan(
            "https://example.test/",
            &[
                ("respect_robots", json!(true)),
                ("render_mode", json!("auto_switch")),
            ],
        );
        let acquired = adapter
            .acquire(&plan, &pages(&plan, &example(&["/a"])))
            .await
            .unwrap();
        assert_eq!(render.1.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert!(acquired.fetched_items.is_empty());
        assert!(codes(&acquired).contains(&code.to_string()), "{status}");
    }
}
