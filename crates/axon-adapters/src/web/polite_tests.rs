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
