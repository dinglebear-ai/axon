//! Runs that reach only some known pages, because a fetch fails or a limit stops them.
use super::*;

/// Fetches normally except for one page, and records every requested URL.
struct OnePageDown {
    down: &'static str,
    requested: std::sync::Mutex<Vec<String>>,
}

impl OnePageDown {
    fn new(down: &'static str) -> Arc<Self> {
        Arc::new(Self {
            down,
            requested: Default::default(),
        })
    }
}

#[async_trait::async_trait]
impl axon_adapters::boundary::FetchProvider for OnePageDown {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchedResource, ApiError> {
        self.requested.lock().unwrap().push(request.uri.clone());
        if request.uri.ends_with(self.down) {
            return Err(ApiError::new(
                "provider.test_fetch_failure",
                ErrorStage::Fetching,
                "injected page fetch failure",
            ));
        }
        axon_adapters::boundary::FetchProvider::fetch(
            &FakeAdapterProviders::new().with_fetch_text(
                "This refreshed documentation still explains safe publication and useful searchable information. ".repeat(4),
            ),
            request,
        )
        .await
    }
    async fn capabilities(&self) -> Result<ProviderCapability, ApiError> {
        axon_adapters::boundary::FetchProvider::capabilities(&FakeAdapterProviders::new()).await
    }
}

impl Fixture {
    /// Two committed pages under the current processing configuration.
    async fn seeded(down: &'static str) -> (Self, IndexCounts, Arc<OnePageDown>) {
        let mut fixture = Self::new();
        let initial = fixture
            .run(SourceRefreshPolicy::IfStale, None)
            .await
            .unwrap();
        let fetch = OnePageDown::new(down);
        Arc::get_mut(&mut fixture.adapter).unwrap().web =
            WebSourceAdapter::new(fetch.clone(), Arc::new(FakeAdapterProviders::new()));
        (fixture, initial, fetch)
    }

    /// Leave the second page as an earlier failed attempt would.
    async fn fail_second_page(&self, initial: &IndexCounts) -> ManifestItem {
        let second = initial.published_manifest.as_ref().unwrap().items[1].clone();
        let mut rows = self.committed_statuses(initial).await;
        rows.retain(|row| row.source_item_key == second.source_item_key);
        for row in &mut rows {
            row.generation = Some(SourceGenerationId::new("failed-attempt"));
            row.status = DocumentLifecycleStatus::Failed;
        }
        self.ledger.update_document_statuses(rows).await.unwrap();
        second
    }

    async fn committed_statuses(&self, counts: &IndexCounts) -> Vec<DocumentStatus> {
        let manifest = counts.published_manifest.as_ref().unwrap();
        let mut rows = self
            .ledger
            .document_statuses_for_items(
                counts.source_id.clone(),
                manifest
                    .items
                    .iter()
                    .map(|item| item.source_item_key.clone())
                    .collect(),
            )
            .await
            .unwrap();
        rows.retain(|row| row.generation.as_ref() == Some(&counts.generation));
        rows
    }
}

#[tokio::test]
async fn forced_refresh_keeps_a_known_page_that_is_down() {
    let (fixture, _, _) = Fixture::seeded("b").await;
    // Page b is known but not rediscovered, so the forced run rebuilds it.
    fixture.adapter.omit_second.store(true, Ordering::Relaxed);
    let refreshed = fixture.run(SourceRefreshPolicy::Force, None).await.unwrap();
    assert_eq!(refreshed.documents_prepared, 1);
    assert_eq!(refreshed.removed, 0);
    assert!(
        refreshed
            .warnings
            .iter()
            .any(|warning| warning.source_item_key.is_some() && warning.degrades_completion())
    );
    assert_eq!(fixture.committed_statuses(&refreshed).await.len(), 2);
    assert!(
        refreshed
            .warnings
            .iter()
            .any(|warning| warning.message.contains("kept the previously indexed copy")),
        "{:?}",
        refreshed.warnings
    );
}

#[tokio::test]
async fn forced_refresh_stops_at_the_item_limit_and_carries_the_rest() {
    let (fixture, _, fetch) = Fixture::seeded("none").await;
    fixture.adapter.omit_second.store(true, Ordering::Relaxed);
    let refreshed = fixture
        .run(SourceRefreshPolicy::Force, Some(1))
        .await
        .unwrap();
    assert_eq!(fetch.requested.lock().unwrap().len(), 1);
    assert_eq!(refreshed.documents_prepared, 1);
    assert_eq!(refreshed.removed, 0);
    let warning = refreshed
        .warnings
        .iter()
        .find(|warning| warning.code == "source.refresh.limit_reached")
        .expect("the partial refresh must be reported");
    assert!(warning.degrades_completion());
    assert_eq!(fixture.committed_statuses(&refreshed).await.len(), 2);
}

#[tokio::test]
async fn discovery_truncated_by_the_item_limit_is_reported() {
    let fixture = Fixture::new();
    let first = fixture
        .run(SourceRefreshPolicy::IfStale, Some(1))
        .await
        .unwrap();
    let warning = first
        .warnings
        .iter()
        .find(|warning| warning.code == "source.refresh.limit_reached")
        .expect("truncated discovery must be reported");
    assert!(
        !warning.degrades_completion(),
        "stopping where the caller asked is not a degraded result"
    );
}

#[tokio::test]
async fn failed_attempt_does_not_block_the_next_partial_refresh() {
    for (down, recovers) in [("none", true), ("b", false)] {
        let (fixture, initial, fetch) = Fixture::seeded(down).await;
        let second = fixture.fail_second_page(&initial).await;
        fixture.adapter.omit_second.store(true, Ordering::Relaxed);
        let result = fixture.run(SourceRefreshPolicy::IfStale, None).await;
        assert!(
            fetch
                .requested
                .lock()
                .unwrap()
                .contains(&second.canonical_uri),
            "the unverified page must be fetched again"
        );
        if recovers {
            let refreshed = result.unwrap();
            assert_eq!(refreshed.removed, 0);
            assert_eq!(fixture.committed_statuses(&refreshed).await.len(), 2);
            continue;
        }
        let error = result.unwrap_err();
        let api = error.downcast_ref::<ApiError>().expect("typed error");
        assert_eq!(api.code.to_string(), "source.refresh.inventory_incomplete");
        assert_eq!(
            fixture
                .ledger
                .committed_generation(&initial.source_id)
                .await,
            Some(initial.generation)
        );
    }
}

#[tokio::test]
async fn unverified_pages_do_not_push_a_refresh_past_the_item_limit() {
    let (fixture, initial, fetch) = Fixture::seeded("none").await;
    fixture.fail_second_page(&initial).await;
    fixture.adapter.omit_second.store(true, Ordering::Relaxed);
    let error = fixture
        .run(SourceRefreshPolicy::Force, Some(1))
        .await
        .unwrap_err();
    let api = error.downcast_ref::<ApiError>().expect("typed error");
    assert_eq!(api.code.to_string(), "source.refresh.inventory_limit");
    assert!(fetch.requested.lock().unwrap().is_empty());
    assert_eq!(
        fixture
            .ledger
            .committed_generation(&initial.source_id)
            .await,
        Some(initial.generation)
    );
}
