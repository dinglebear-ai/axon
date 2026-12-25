use httpmock::prelude::*;
use serde_json::json;

use super::*;
use crate::SourceAdapter;
use crate::boundary::FakeAdapterProviders;
use crate::providers::chrome_render::{ChromeRenderConfig, ChromeRenderProvider};
use crate::providers::http_fetch::{HttpFetchConfig, HttpFetchProvider};
use crate::web::WebSourceAdapter;
use crate::web_tests::{manifest_diff, web_plan};

/// A site that records when each request started and finished.
#[derive(Default)]
struct Site {
    robots: Option<&'static str>,
    sitemap: Option<&'static str>,
    robots_down: bool,
    /// Which paths answer 403.
    forbids: Option<fn(&str) -> bool>,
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
        } else if uri.ends_with("/sitemap.xml") {
            self.sitemap.unwrap_or("page")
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
        let path = url::Url::parse(&uri).unwrap().path().to_string();
        if self.forbids.is_some_and(|forbids| forbids(&path)) {
            page.status = 403;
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
async fn robots_rules_are_read_once_for_each_origin() {
    let site = Arc::new(Site {
        robots: Some("User-agent: *\nAllow: /\n"),
        ..Site::default()
    });
    let plan = plan("https://example.test/", &[("respect_robots", json!(true))]);
    let urls = [
        "https://example.test/a",
        "https://www.example.test/b",
        "https://example.test/c",
    ]
    .map(String::from);

    site_adapter(&site)
        .acquire(&plan, &pages(&plan, &urls))
        .await
        .unwrap();

    let mut read = site.paths();
    read.retain(|uri| uri.ends_with("/robots.txt"));
    read.sort();
    assert_eq!(
        read,
        [
            "https://example.test/robots.txt",
            "https://www.example.test/robots.txt"
        ]
    );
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
        .acquire(&plan, &pages(&plan, &example(&["/a", "/b"])))
        .await
        .unwrap();

    assert_eq!(site.paths(), example(&["/robots.txt"]), "it is asked once");
    assert_eq!(codes(&acquired), ["web.robots.unavailable"; 2]);
}

#[tokio::test]
async fn a_very_long_crawl_delay_fails_the_site_at_once() {
    let site = Arc::new(Site {
        robots: Some("User-agent: *\nCrawl-delay: 3600\n"),
        ..Site::default()
    });
    let plan = plan("https://example.test/", &[("respect_robots", json!(true))]);
    let diff = pages(&plan, &example(&["/a", "/b"]));
    let adapter = site_adapter(&site);

    let acquired = tokio::time::timeout(Duration::from_secs(5), adapter.acquire(&plan, &diff))
        .await
        .expect("must not sleep")
        .unwrap();

    assert_eq!(site.paths(), example(&["/robots.txt"]));
    assert_eq!(codes(&acquired), ["web.robots.crawl_delay_too_long"; 2]);
}

/// Some hosts answer 403 for every file that does not exist.
#[tokio::test]
async fn a_403_for_a_guessed_file_does_not_count_against_the_site() {
    let site = Arc::new(Site {
        forbids: Some(|path| path.ends_with(".xml") || path.ends_with(".txt")),
        ..Site::default()
    });
    let adapter = site_adapter(&site);
    let plan = plan("https://example.test/", &[("respect_robots", json!(true))]);

    adapter.discover(&plan).await.unwrap();
    let acquired = adapter
        .acquire(&plan, &pages(&plan, &example(&["/a", "/b"])))
        .await
        .unwrap();

    assert_eq!(codes(&acquired), [""; 0]);
    assert_eq!(acquired.fetched_items.len(), 2);
}

#[tokio::test]
async fn a_403_for_the_requested_page_counts_during_discovery() {
    let site = Arc::new(Site {
        forbids: Some(|path| matches!(path, "/" | "/b")),
        ..Site::default()
    });
    let adapter = site_adapter(&site);
    let plan = plan("https://example.test/", &[("delay_ms", json!(1))]);

    let _ = adapter.discover(&plan).await;
    let acquired = adapter
        .acquire(&plan, &pages(&plan, &example(&["/b", "/c"])))
        .await
        .unwrap();

    assert_eq!(
        codes(&acquired),
        ["web.fetch.error_status", "web.site.refused"]
    );
}

#[tokio::test]
async fn www_and_a_trailing_dot_share_one_turn() {
    let site = Arc::new(Site::default());
    let plan = plan("https://example.test/", &[("delay_ms", json!(50))]);
    let urls = [
        "https://example.test/a",
        "https://www.example.test/b",
        "https://example.test./c",
    ]
    .map(String::from);

    site_adapter(&site)
        .acquire(&plan, &pages(&plan, &urls))
        .await
        .unwrap();

    assert_eq!(site.paths().len(), 3);
    assert!(site.shortest_pause().expect("no overlap") >= Duration::from_millis(50));
}

/// The bound on the root render must not cover the pause before it.
#[tokio::test]
async fn a_pause_longer_than_the_render_timeout_does_not_fail_discovery() {
    struct CountsRenders(std::sync::atomic::AtomicUsize);
    #[async_trait]
    impl RenderProvider for CountsRenders {
        async fn render(&self, request: RenderRequest) -> Result<RenderedResource> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            assert_eq!(request.timeout_ms, Some(20));
            FakeAdapterProviders::new().render(request).await
        }
        async fn capabilities(&self) -> Result<ProviderCapability> {
            RenderProvider::capabilities(&FakeAdapterProviders::new()).await
        }
    }
    let render = Arc::new(CountsRenders(Default::default()));
    let adapter = WebSourceAdapter::new(Arc::new(Site::default()), render.clone());
    let plan = plan("https://example.test/", &[("delay_ms", json!(100))]);
    let (fetch, render_politely) = adapter.providers(&plan, true);
    let cfg = axon_core::config::Config {
        discover_sitemaps: false,
        discover_llms_txt: false,
        render_mode: axon_core::config::RenderMode::Chrome,
        request_timeout_ms: Some(20),
        ..Default::default()
    };

    crate::web_engine::engine::discover_site_urls(
        &cfg,
        "https://example.test/",
        fetch,
        render_politely,
    )
    .await
    .unwrap();

    assert_eq!(render.0.load(std::sync::atomic::Ordering::Relaxed), 1);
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
    assert_eq!(
        codes(&acquired),
        [
            "web.fetch.error_status",
            "web.site.refused",
            "web.site.refused"
        ]
    );
    for warning in &acquired.header.warnings {
        assert!(warning.message.contains("HTTP 429"), "{}", warning.message);
        assert!(warning.retryable, "a final failure drops the indexed copy");
    }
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
            "web.fetch.error_status",
            "web.site.refused"
        ]
    );
}

#[tokio::test]
async fn refused_renders_stop_the_site_too() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    for (status, asked) in [(429, 1), (403, 2)] {
        let server = MockServer::start_async().await;
        server
            .mock_async(|when, then| {
                when.path("/robots.txt");
                then.status(404);
            })
            .await;
        let refused = server
            .mock_async(|when, then| {
                when.path_includes("/refused");
                then.status(status).body("go away");
            })
            .await;
        // `auto_switch` stops after its plain HTTP attempt, so no browser starts.
        let adapter = WebSourceAdapter::new(
            Arc::new(HttpFetchProvider::new(HttpFetchConfig::default())),
            Arc::new(ChromeRenderProvider::new(ChromeRenderConfig::default())),
        );
        let plan = plan(
            &server.url("/"),
            &[
                ("respect_robots", json!(true)),
                ("render_mode", json!("auto_switch")),
            ],
        );
        let urls = [1, 2, 3].map(|page| server.url(format!("/refused/{page}")));

        let acquired = adapter.acquire(&plan, &pages(&plan, &urls)).await.unwrap();

        assert_eq!(refused.calls_async().await, asked, "HTTP {status}");
        let mut expected = vec!["web.fetch.error_status"; asked];
        expected.resize(3, "web.site.refused");
        assert_eq!(codes(&acquired), expected, "HTTP {status}");
    }
}

/// A site on `[::1]` whose `/start` redirects to `/hop`, and every other path
/// to `target`.
async fn redirecting_site(target: String) -> std::io::Result<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("[::1]:0").await?;
    let origin = format!("http://{}", listener.local_addr()?);
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = [0; 4096];
            let read = stream.read(&mut request).await.unwrap_or_default();
            let start = request[..read].starts_with(b"GET /start ");
            let location = if start { "/hop" } else { target.as_str() };
            let reply = format!(
                "HTTP/1.1 302 Found\r\nlocation: {location}\r\n\
                 content-length: 0\r\nconnection: close\r\n\r\n"
            );
            let _ = stream.write_all(reply.as_bytes()).await;
        }
    });
    Ok(origin)
}

/// Read a page that redirects, in two hops, to a server on `127.0.0.1`. Returns
/// the acquisition and how often that server was contacted.
async fn read_redirecting_site(
    options: &[(&str, serde_json::Value)],
) -> (SourceAcquisition, usize) {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let target = MockServer::start_async().await;
    let contacted = target
        .mock_async(|when, then| {
            when.any_request();
            then.status(200).body("<p>tender list</p>".repeat(40));
        })
        .await;
    let site = redirecting_site(target.url("/tenders")).await.unwrap();
    let adapter = WebSourceAdapter::new(
        Arc::new(HttpFetchProvider::new(HttpFetchConfig::default())),
        Arc::new(ChromeRenderProvider::new(ChromeRenderConfig::default())),
    );
    let plan = plan(&site, options);
    let items = pages(&plan, &[format!("{site}/start")]);
    let acquired = adapter.acquire(&plan, &items).await.unwrap();
    (acquired, contacted.calls_async().await)
}

#[tokio::test]
async fn a_redirect_to_an_excluded_host_never_contacts_it() {
    // `auto_switch` stops after its plain HTTP attempt, so no browser starts.
    for mode in ["http", "auto_switch"] {
        for extra in [json!(0), json!(1)] {
            let (acquired, contacted) = read_redirecting_site(&[
                ("render_mode", json!(mode)),
                ("delay_ms", extra),
                ("exclude_hosts", json!(["127.0.0.1"])),
            ])
            .await;
            assert_eq!(contacted, 0, "{mode}");
            assert!(acquired.fetched_items.is_empty(), "{mode}");
            assert_eq!(codes(&acquired), ["web.fetch.excluded_host"], "{mode}");
            let warning = &acquired.header.warnings[0];
            assert!(!warning.retryable, "{mode}");
            assert!(
                warning.message.contains("excluded host 127.0.0.1")
                    && warning.message.contains("/tenders"),
                "{}",
                warning.message
            );
        }
    }
}

async fn serve(server: &MockServer, path: &str, status: u16, body: &str) {
    server
        .mock_async(|when, then| {
            when.path(path);
            then.status(status).body(body);
        })
        .await;
}

async fn redirect(server: &MockServer, path: &str, to: String) {
    server
        .mock_async(|when, then| {
            when.path(path);
            then.status(302).header("location", to);
        })
        .await;
}

fn real_adapter() -> WebSourceAdapter {
    WebSourceAdapter::new(
        Arc::new(HttpFetchProvider::new(HttpFetchConfig::default())),
        Arc::new(ChromeRenderProvider::new(ChromeRenderConfig::default())),
    )
}

/// Each server has its own port, so each one is its own site.
#[tokio::test]
async fn a_429_after_a_redirect_stops_the_host_that_sent_it() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let (first, second) = (
        MockServer::start_async().await,
        MockServer::start_async().await,
    );
    let refused = second
        .mock_async(|when, then| {
            when.path("/busy");
            then.status(429);
        })
        .await;
    redirect(&first, "/1", second.url("/busy")).await;
    redirect(&first, "/2", second.url("/busy")).await;
    serve(&first, "/ok", 200, "ok").await;
    let plan = plan(&first.url("/"), &[("delay_ms", json!(1))]);
    let urls = ["/1", "/2", "/ok"].map(|path| first.url(path));

    let acquired = real_adapter()
        .acquire(&plan, &pages(&plan, &urls))
        .await
        .unwrap();

    assert_eq!(refused.calls_async().await, 1);
    assert_eq!(
        codes(&acquired),
        ["web.fetch.error_status", "web.site.refused"]
    );
    assert_eq!(
        acquired.fetched_items.len(),
        1,
        "the first host still reads"
    );
}

#[tokio::test]
async fn a_render_that_ends_on_another_host_stops_that_host() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let (first, second) = (
        MockServer::start_async().await,
        MockServer::start_async().await,
    );
    // Long enough for `auto_switch` to stop after its plain HTTP attempt.
    let body = "<p>tender list</p>".repeat(40);
    redirect(&first, "/1", second.url("/busy")).await;
    serve(&second, "/busy", 429, "").await;
    serve(&first, "/ok", 200, &body).await;
    serve(&second, "/ok", 200, &body).await;
    let adapter = real_adapter();
    let options = [
        ("delay_ms", json!(1)),
        ("render_mode", json!("auto_switch")),
    ];
    let plan = plan(&first.url("/"), &options);
    let mut seen = Vec::new();
    for url in [first.url("/1"), first.url("/ok"), second.url("/ok")] {
        let acquired = adapter.acquire(&plan, &pages(&plan, &[url])).await.unwrap();
        seen.extend(codes(&acquired));
        seen.push(acquired.fetched_items.len().to_string());
    }

    assert_eq!(
        seen,
        ["web.fetch.error_status", "0", "1", "web.site.refused", "0"]
    );
}

#[tokio::test]
async fn a_redirect_without_a_target_ends_the_read() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let server = MockServer::start_async().await;
    redirect(&server, "/1", server.url("/nowhere")).await;
    let nowhere = server
        .mock_async(|when, then| {
            when.path("/nowhere");
            then.status(302);
        })
        .await;
    let plan = plan(&server.url("/"), &[("delay_ms", json!(1))]);
    let pages = pages(&plan, &[server.url("/1")]);

    let read = real_adapter();
    let read = read.acquire(&plan, &pages);
    let _ = tokio::time::timeout(Duration::from_secs(20), read)
        .await
        .expect("the read ends");

    assert_eq!(nowhere.calls_async().await, 1);
}

#[tokio::test]
async fn robots_rules_follow_the_user_agent_header() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let server = MockServer::start_async().await;
    let rules = "User-agent: LeadBot\nDisallow: /\n";
    serve(&server, "/robots.txt", 200, rules).await;
    serve(&server, "/1", 200, "ok").await;
    for (agent, read) in [("LeadBot/1.0", 0), ("OtherBot/1.0", 1)] {
        let options = [
            ("respect_robots", json!(true)),
            ("render_mode", json!("http")),
            ("headers", json!({"user-agent": agent})),
        ];
        let plan = plan(&server.url("/"), &options);
        let acquired = real_adapter()
            .acquire(&plan, &pages(&plan, &[server.url("/1")]))
            .await
            .unwrap();
        assert_eq!(acquired.fetched_items.len(), read, "{agent}");
    }
}

#[tokio::test]
async fn robots_rules_of_a_redirect_target_apply() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let (first, second) = (
        MockServer::start_async().await,
        MockServer::start_async().await,
    );
    serve(&first, "/robots.txt", 404, "").await;
    redirect(&first, "/1", second.url("/private")).await;
    // The rules themselves may live on another host.
    redirect(&second, "/robots.txt", first.url("/rules")).await;
    serve(&first, "/rules", 200, "User-agent: *\nDisallow: /private\n").await;
    let private = second
        .mock_async(|when, then| {
            when.path("/private");
            then.status(200).body("private");
        })
        .await;
    let plan = plan(&first.url("/"), &[("respect_robots", json!(true))]);

    let acquired = real_adapter()
        .acquire(&plan, &pages(&plan, &[first.url("/1")]))
        .await
        .unwrap();

    assert_eq!(private.calls_async().await, 0);
    assert_eq!(codes(&acquired), ["web.robots.disallowed"]);
}

#[tokio::test]
async fn hosts_that_redirect_to_each_other_do_not_deadlock() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let (first, second) = (
        MockServer::start_async().await,
        MockServer::start_async().await,
    );
    for (from, to) in [(&first, &second), (&second, &first)] {
        redirect(from, "/robots.txt", to.url("/rules")).await;
        serve(from, "/rules", 200, "").await;
        redirect(from, "/go", to.url("/ok")).await;
        serve(from, "/ok", 200, "ok").await;
    }
    let options = [("respect_robots", json!(true)), ("delay_ms", json!(30))];
    let plan = plan(&first.url("/"), &options);
    let diff = pages(&plan, &[first.url("/go"), second.url("/go")]);
    let adapter = real_adapter();
    let started = Instant::now();

    let acquired = tokio::time::timeout(Duration::from_secs(20), adapter.acquire(&plan, &diff))
        .await
        .expect("no deadlock")
        .unwrap();

    assert_eq!(acquired.fetched_items.len(), 2, "{:?}", codes(&acquired));
    // Each host answers four requests, with a pause before the last three.
    assert!(started.elapsed() >= Duration::from_millis(3 * 30));
}

/// Finds that every page is a PDF, so that each one is fetched directly.
struct FindsPdf;

#[async_trait]
impl RenderProvider for FindsPdf {
    async fn render(&self, request: RenderRequest) -> Result<RenderedResource> {
        let mut page = FakeAdapterProviders::new().render(request).await?;
        page.metadata
            .insert("web_content_type".into(), json!("application/pdf"));
        Ok(page)
    }

    async fn capabilities(&self) -> Result<ProviderCapability> {
        RenderProvider::capabilities(&FakeAdapterProviders::new()).await
    }
}

fn pdf_adapter() -> WebSourceAdapter {
    WebSourceAdapter::new(
        Arc::new(HttpFetchProvider::new(HttpFetchConfig::default())),
        Arc::new(FindsPdf),
    )
}

#[tokio::test]
async fn pdf_fetches_wait_their_turn_and_stop_with_the_site() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    for (status, delay) in [(429, 1), (404, 100)] {
        let server = MockServer::start_async().await;
        let asked = server
            .mock_async(|when, then| {
                when.any_request();
                then.status(status);
            })
            .await;
        let options = [("render_mode", json!("chrome")), ("delay_ms", json!(delay))];
        let plan = plan(&server.url("/"), &options);
        // The first is found during a render; the second is known by its name.
        let urls = ["/ViewFile/12", "/agenda.pdf"].map(|path| server.url(path));
        let started = Instant::now();

        let acquired = pdf_adapter()
            .acquire(&plan, &pages(&plan, &urls))
            .await
            .unwrap();

        if status == 429 {
            assert_eq!(asked.calls_async().await, 1);
            assert_eq!(
                codes(&acquired),
                ["web.fetch.error_status", "web.site.refused"]
            );
        } else {
            // One render and two fetches, with a pause before each fetch.
            assert_eq!(asked.calls_async().await, 2);
            assert!(started.elapsed() >= Duration::from_millis(2 * delay));
        }
    }
}

#[tokio::test]
async fn pdf_fetches_never_follow_a_redirect_to_an_excluded_host() {
    let _loopback = axon_core::http::LoopbackGuard::allow();
    let target = MockServer::start_async().await;
    let contacted = target
        .mock_async(|when, then| {
            when.any_request();
            then.status(200);
        })
        .await;
    let site = redirecting_site(target.url("/agenda")).await.unwrap();
    let options = [
        ("render_mode", json!("chrome")),
        ("exclude_hosts", json!(["127.0.0.1"])),
    ];
    let plan = plan(&site, &options);
    let urls = ["/start", "/agenda.pdf"].map(|path| format!("{site}{path}"));

    let acquired = pdf_adapter()
        .acquire(&plan, &pages(&plan, &urls))
        .await
        .unwrap();

    assert_eq!(contacted.calls_async().await, 0);
    assert_eq!(codes(&acquired), ["web.fetch.excluded_host"; 2]);
}

#[tokio::test]
async fn a_redirect_to_a_host_that_is_not_excluded_is_followed() {
    let (acquired, contacted) = read_redirecting_site(&[
        ("render_mode", json!("http")),
        ("exclude_hosts", json!(["7.0.0.1", "example.test"])),
    ])
    .await;
    assert_eq!(contacted, 1);
    assert_eq!(acquired.fetched_items.len(), 1);
}

#[tokio::test]
async fn excluded_hosts_match_subdomains_but_not_lookalikes() {
    let site = Arc::new(Site::default());
    let plan = plan(
        "https://example.test/",
        &[("exclude_hosts", json!(["BonfireHub.com"]))],
    );
    let urls = [
        "https://bonfirehub.com/a",
        "https://county.bonfirehub.com/a",
        "https://notbonfirehub.com/a",
        "https://bonfirehub.com.example.test/a",
    ]
    .map(String::from);

    let acquired = site_adapter(&site)
        .acquire(&plan, &pages(&plan, &urls))
        .await
        .unwrap();

    let mut read = site.paths();
    read.sort();
    assert_eq!(read, [urls[3].clone(), urls[2].clone()]);
    assert_eq!(codes(&acquired), ["web.fetch.excluded_host"; 2]);
}

/// Discovery reads the seed, robots.txt, sitemaps, llms.txt and the root page.
#[tokio::test]
async fn discovery_neither_contacts_nor_lists_an_excluded_host() {
    let site = Arc::new(Site {
        robots: Some("Sitemap: https://files.example.test/sitemap.xml\n"),
        sitemap: Some(
            "<urlset><url><loc>https://example.test/a</loc></url>\
             <url><loc>https://files.example.test/b</loc></url></urlset>",
        ),
        ..Site::default()
    });
    let plan = plan(
        "https://example.test/",
        &[
            ("include_subdomains", json!(true)),
            ("exclude_hosts", json!(["files.example.test"])),
        ],
    );

    let manifest = site_adapter(&site).discover(&plan).await.unwrap();

    let listed: Vec<_> = manifest
        .items
        .iter()
        .map(|item| item.canonical_uri.as_str())
        .collect();
    assert!(listed.contains(&"https://example.test/a"), "{listed:?}");
    for uri in listed
        .into_iter()
        .chain(site.paths().iter().map(String::as_str))
    {
        assert!(!uri.contains("files.example.test"), "{uri}");
    }
}
