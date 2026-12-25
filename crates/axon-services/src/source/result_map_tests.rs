use super::{IndexCounts, adapter_ref, empty_index_warning, to_source_result};
use axon_api::source::{
    GraphWriteSummary, JobId, LifecycleStatus, Severity, SourceCounts, SourceGenerationId,
    SourceId, SourceKind, SourceScope, SourceWarning,
};

fn counts(warnings: Vec<SourceWarning>) -> IndexCounts {
    IndexCounts {
        documents_skipped: 0,
        job_id: JobId::new(uuid::Uuid::nil()),
        source_id: SourceId::new("src_result_status"),
        generation: SourceGenerationId::new("gen_result_status"),
        items_discovered: 1,
        documents_prepared: 1,
        chunks_prepared: 1,
        vector_points_written: 1,
        removed: 0,
        published_manifest: None,
        graph_candidates: Vec::new(),
        warnings,
        artifacts: Vec::new(),
        inline: None,
    }
}

fn graph() -> GraphWriteSummary {
    GraphWriteSummary {
        nodes_upserted: 0,
        edges_upserted: 0,
        evidence_records: 0,
        degraded: false,
    }
}

#[test]
fn warning_bearing_source_result_is_completed_degraded() {
    let result = to_source_result(
        SourceKind::Web,
        adapter_ref("web"),
        SourceScope::Page,
        "https://example.test".to_string(),
        counts(vec![SourceWarning {
            code: "source.test.degraded".to_string(),
            severity: Severity::Warning,
            message: "deferred cleanup".to_string(),
            source_item_key: None,
            retryable: true,
        }]),
        graph(),
    );

    assert_eq!(result.status, LifecycleStatus::CompletedDegraded);
    assert_eq!(result.ledger.status, LifecycleStatus::CompletedDegraded);
}

#[test]
fn warning_free_source_result_is_completed() {
    let result = to_source_result(
        SourceKind::Web,
        adapter_ref("web"),
        SourceScope::Page,
        "https://example.test".to_string(),
        counts(Vec::new()),
        graph(),
    );

    assert_eq!(result.status, LifecycleStatus::Completed);
    assert_eq!(result.ledger.status, LifecycleStatus::Completed);
}

#[test]
fn informational_notice_does_not_degrade_source_result() {
    let result = to_source_result(
        SourceKind::Git,
        adapter_ref("git"),
        SourceScope::Repo,
        "github://example/repo".to_string(),
        counts(vec![SourceWarning {
            code: "document.content.pre_chunk_redacted".to_string(),
            severity: Severity::Info,
            message: "content was scrubbed".to_string(),
            source_item_key: None,
            retryable: false,
        }]),
        graph(),
    );

    assert_eq!(result.status, LifecycleStatus::Completed);
    assert_eq!(result.ledger.status, LifecycleStatus::Completed);
    assert_eq!(result.warnings.len(), 1);
}

#[test]
fn fallback_source_counts_preserve_discovered_items() {
    let mut counts = counts(Vec::new());
    counts.items_discovered = 7;
    counts.documents_prepared = 3;

    let result = to_source_result(
        SourceKind::Web,
        adapter_ref("web"),
        SourceScope::Site,
        "https://example.test".to_string(),
        counts,
        graph(),
    );

    assert_eq!(result.counts.items_total, 7);
    assert_eq!(result.counts.documents_total, 3);
}

#[test]
fn empty_index_warning_says_why_but_spares_maps_and_unchanged_refreshes() {
    let totals = |documents_total| SourceCounts {
        documents_skipped: 3,
        items_total: 3,
        items_changed: 0,
        documents_total,
        chunks_total: 0,
        vector_points_total: 0,
        bytes_total: 0,
    };
    let warn = |kind, scope, documents| {
        empty_index_warning(kind, scope, &totals(documents), Some("sitemap blocked"))
    };
    let warning = warn(SourceKind::Web, SourceScope::Site, 0).unwrap();
    assert_eq!(warning.code, "source.index.no_documents");
    assert!(warning.degrades_completion());
    for detail in ["3 item", "3 skipped", "sitemap blocked"] {
        assert!(warning.message.contains(detail), "{}", warning.message);
    }
    assert!(warn(SourceKind::Web, SourceScope::Map, 0).is_none());
    assert!(warn(SourceKind::Web, SourceScope::Site, 5).is_none());
    // A file too short to search is skipped, which is not a failed crawl.
    assert!(warn(SourceKind::Local, SourceScope::File, 0).is_none());
}
