//! Mapping from the per-family `*SourceIndexOutput` shape to the
//! transport-neutral [`SourceResult`] DTO.
//!
//! Every family bridge returns the same numeric shape (documents/chunks/
//! vector-points/generation/source-id + a `removed_*` count that differs only in
//! field name). This module normalizes that into [`IndexCounts`] and maps it
//! onto a [`SourceResult`] via [`to_source_result`], so each dispatch arm shares
//! one mapping instead of hand-building the DTO.

use axon_api::source::{
    AdapterRef, GraphCandidate, GraphWriteSummary, JobDescriptor, JobId, LedgerSummary,
    LifecycleStatus, Severity, SourceCounts, SourceGenerationId, SourceId, SourceKind,
    SourceManifest, SourceResult, SourceScope, SourceWarning,
};
use axon_error::ApiError;
use uuid::Uuid;

/// The normalized numeric shape shared by every `*SourceIndexOutput`.
///
/// The bridges name their removal count differently (`removed_files`,
/// `removed_entries`, `removed_pages`, …); this collapses them to a single
/// `removed` field so mapping is uniform.
#[derive(Debug, Clone)]
pub struct IndexCounts {
    pub documents_skipped: u64,
    pub job_id: JobId,
    pub source_id: SourceId,
    pub generation: SourceGenerationId,
    /// Total source items observed in the published manifest.
    pub items_discovered: u64,
    pub documents_prepared: u64,
    pub chunks_prepared: u64,
    pub vector_points_written: u64,
    pub removed: u64,
    /// The already-published manifest carried forward for graph construction.
    /// Keeping ownership here avoids dropping it after publication only to
    /// deserialize the same corpus from SQLite moments later.
    pub published_manifest: Option<SourceManifest>,
    /// Parser-produced graph candidates carried up from every prepared
    /// document in this generation (`source-pipeline.md`'s `parsing` stage
    /// output), forwarded to the `graphing` stage instead of being dropped
    /// after vectorization.
    pub graph_candidates: Vec<GraphCandidate>,
    /// Non-fatal adapter/service degradations collected during acquisition or
    /// preparation and surfaced on the transport-neutral result.
    pub warnings: Vec<SourceWarning>,
    pub artifacts: Vec<axon_api::source::ArtifactRef>,
    pub inline: Option<axon_api::source::InlineSourceResult>,
}

/// Build a [`SourceResult`] from a family's normalized index output.
///
/// `kind`/`adapter`/`scope` identify the routed family; `counts` carries the
/// bridge's numeric result; `graph` is the summary of the baseline source-graph
/// write. Successful results with non-fatal warnings are
/// `CompletedDegraded`; warning-free results are `Completed`. Hard acquisition
/// or data-plane failures are surfaced as an `Err` before this is reached.
pub fn to_source_result(
    kind: SourceKind,
    adapter: AdapterRef,
    scope: SourceScope,
    canonical_uri: String,
    counts: IndexCounts,
    graph: GraphWriteSummary,
) -> SourceResult {
    to_source_result_with_counts(kind, adapter, scope, canonical_uri, counts, graph, None)
}

pub fn to_source_result_with_counts(
    kind: SourceKind,
    adapter: AdapterRef,
    scope: SourceScope,
    canonical_uri: String,
    counts: IndexCounts,
    graph: GraphWriteSummary,
    authoritative_counts: Option<SourceCounts>,
) -> SourceResult {
    let source_counts = authoritative_counts.unwrap_or(SourceCounts {
        documents_skipped: counts.documents_skipped,
        items_total: counts.items_discovered,
        items_changed: counts.documents_prepared,
        documents_total: counts.documents_prepared,
        chunks_total: counts.chunks_prepared,
        vector_points_total: counts.vector_points_written,
        bytes_total: 0,
    });

    let status = if counts
        .warnings
        .iter()
        .any(SourceWarning::degrades_completion)
    {
        LifecycleStatus::CompletedDegraded
    } else {
        LifecycleStatus::Completed
    };
    let ledger = LedgerSummary {
        source_id: counts.source_id.clone(),
        generation: counts.generation.clone(),
        committed_generation: Some(counts.generation.clone()),
        status,
        counts: source_counts.clone(),
    };

    SourceResult {
        job_id: counts.job_id,
        source_id: counts.source_id,
        canonical_uri,
        source_kind: kind,
        adapter,
        scope,
        status,
        ledger,
        graph,
        counts: source_counts,
        warnings: counts.warnings,
        inline: counts.inline,
        job: None,
        watch: None,
        artifacts: counts.artifacts,
        errors: Vec::new(),
    }
}

/// Explain a web source that ended up holding no documents, so an empty crawl
/// never reads as a clean success. `counts` must be the source's final totals: an
/// unchanged refresh prepares nothing but still holds its earlier documents.
pub(super) fn empty_index_warning(
    kind: SourceKind,
    scope: SourceScope,
    counts: &SourceCounts,
    discovery_warning: Option<&str>,
) -> Option<SourceWarning> {
    if kind != SourceKind::Web || scope == SourceScope::Map || counts.documents_total > 0 {
        return None;
    }
    let mut message = format!(
        "no documents were indexed: {} item(s) discovered, {} skipped; check the source \
         address, scope, and limits",
        counts.items_total, counts.documents_skipped
    );
    if let Some(warning) = discovery_warning {
        message.push_str("; discovery reported: ");
        message.push_str(warning);
    }
    Some(SourceWarning {
        code: "source.index.no_documents".to_string(),
        severity: Severity::Warning,
        message: axon_core::redact::public_diagnostic_text(&message, 4096),
        source_item_key: None,
        retryable: false,
    })
}

/// Build a `SourceResult` for a `SourceRequest` that was enqueued as a
/// detached `JobKind::Source` job instead of dispatched inline.
///
/// `descriptor.status` reflects whatever the unified store returned —
/// normally `Queued` for a freshly-created row, but a matching in-flight or
/// already-`Completed` job returned by an idempotency-key hit surfaces its
/// real status here too. All other counts are zero; the caller polls
/// `job.status_url` for the real outcome.
pub fn queued_result(
    kind: SourceKind,
    adapter: AdapterRef,
    scope: SourceScope,
    canonical_uri: String,
    descriptor: JobDescriptor,
) -> SourceResult {
    let zero = SourceCounts {
        documents_skipped: 0,
        items_total: 0,
        items_changed: 0,
        documents_total: 0,
        chunks_total: 0,
        vector_points_total: 0,
        bytes_total: 0,
    };
    let source_id = SourceId::new(&canonical_uri);
    SourceResult {
        job_id: descriptor.job_id,
        source_id: source_id.clone(),
        canonical_uri,
        source_kind: kind,
        adapter,
        scope,
        status: descriptor.status,
        ledger: LedgerSummary {
            source_id,
            generation: SourceGenerationId::new(""),
            committed_generation: None,
            status: descriptor.status,
            counts: zero.clone(),
        },
        graph: GraphWriteSummary {
            nodes_upserted: 0,
            edges_upserted: 0,
            evidence_records: 0,
            degraded: false,
        },
        counts: zero,
        warnings: Vec::new(),
        inline: None,
        job: Some(descriptor),
        watch: None,
        artifacts: Vec::new(),
        errors: Vec::new(),
    }
}

/// Convenience constructor for an [`AdapterRef`].
pub fn adapter_ref(name: &str) -> AdapterRef {
    AdapterRef {
        name: name.to_string(),
        version: axon_adapters::SOURCE_ADAPTER_CONTRACT_VERSION.to_string(),
    }
}

/// Build a degraded [`SourceResult`] when the data plane is not configured.
///
/// Mirrors the CLI's `require_data_plane` guard, but as a `Failed`
/// `SourceResult` with an explanatory warning instead of an `Err`, so the
/// transport contract (`Ok(SourceResult)`) is preserved.
pub fn degraded_no_data_plane(
    input: &str,
    kind: SourceKind,
    adapter: AdapterRef,
    scope: SourceScope,
) -> SourceResult {
    failed_result(
        input,
        kind,
        adapter,
        scope,
        "data_plane_unconfigured",
        "source indexing requires a running data plane (set qdrant_url + tei_url; \
         available under serve/mcp/--wait)",
    )
}

/// Build a failed [`SourceResult`] for an unsupported / empty input.
pub fn unsupported_result(input: &str, message: &str) -> SourceResult {
    failed_result(
        input,
        SourceKind::Web,
        adapter_ref("unsupported"),
        SourceScope::Site,
        "unsupported_source",
        message,
    )
}

/// Build a failed [`SourceResult`] from a resolving/routing/authorizing-stage
/// [`ApiError`], carrying the error's code/message as the single warning.
pub fn route_error_result(input: &str, err: ApiError) -> SourceResult {
    let mut result = unsupported_result(input, &err.message);
    result.warnings.clear();
    result.warnings.push(SourceWarning {
        code: err.code.0,
        severity: Severity::Failed,
        message: err.message,
        source_item_key: None,
        retryable: false,
    });
    result
}

/// Shared constructor for a `Failed` [`SourceResult`] carrying a single warning.
fn failed_result(
    input: &str,
    kind: SourceKind,
    adapter: AdapterRef,
    scope: SourceScope,
    code: &str,
    message: &str,
) -> SourceResult {
    let zero = SourceCounts {
        documents_skipped: 0,
        items_total: 0,
        items_changed: 0,
        documents_total: 0,
        chunks_total: 0,
        vector_points_total: 0,
        bytes_total: 0,
    };
    let source_id = SourceId::new(input);
    SourceResult {
        job_id: JobId::new(Uuid::nil()),
        source_id: source_id.clone(),
        canonical_uri: input.to_string(),
        source_kind: kind,
        adapter,
        scope,
        status: LifecycleStatus::Failed,
        ledger: LedgerSummary {
            source_id,
            generation: SourceGenerationId::new(""),
            committed_generation: None,
            status: LifecycleStatus::Failed,
            counts: zero.clone(),
        },
        graph: GraphWriteSummary {
            nodes_upserted: 0,
            edges_upserted: 0,
            evidence_records: 0,
            degraded: true,
        },
        counts: zero,
        warnings: vec![SourceWarning {
            code: code.to_string(),
            severity: Severity::Failed,
            message: message.to_string(),
            source_item_key: None,
            retryable: false,
        }],
        inline: None,
        job: None,
        watch: None,
        artifacts: Vec::new(),
        errors: Vec::new(),
    }
}

#[cfg(test)]
#[path = "result_map_tests.rs"]
mod tests;
