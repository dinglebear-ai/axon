//! Run + publish one already-created source generation.
//!
//! Split out of `executor.rs` to stay under the monolith line cap; owns the
//! streaming acquire/normalize/prepare/embed/publish loop
//! (`run_created_generation`) and the terminal ledger/vector-store publish
//! step (`publish_created_generation`).

use axon_api::source::*;

use super::generation_state::{GenerationAccumulator, GenerationStageProgress};
use super::helpers::*;
use super::progress::{ProgressCoordinator, stage_counts};
use super::{
    ACQUIRE_BATCH_SIZE, SOURCE_LEASE_TTL_SECONDS, SourceEventEmitter, SourcePipelineInput,
    acquire_batch_size, artifact_candidates, first_acquire_batch_size, metadata, publish, reuse,
    vectorize,
};
use crate::context::TargetLocalSourceRuntime;
use crate::reserved_call::ArtifactCleanupGuard;
use crate::source::output;
use crate::source::progress as source_progress;
use crate::source::result_map::IndexCounts;

mod batches;
mod candidate_delivery;
mod scheduler;
pub(super) mod setup;

use batches::process_generation_batches;
use candidate_delivery::{finish_candidate_delivery, stage_candidate_delivery};

/// Acquire/normalize/prepare/embed/publish the diff's added+modified items in
/// bounded batches (`ACQUIRE_BATCH_SIZE`) rather than a single
/// `adapter.acquire(&plan, &diff)` call for the whole changed corpus.
///
/// The executor streams each changed generation in bounded diff batches
/// instead of materializing the entire fetched and normalized corpus before
/// prepare/embed/publish. This keeps large git repositories, session
/// directories, and web collections on one bounded-memory execution shape.
#[allow(clippy::too_many_arguments)]
pub(super) async fn run_created_generation(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    emitter: &SourceEventEmitter,
    lease: &LeaseGuard,
    manifest: SourceManifest,
    diff: SourceManifestDiff,
    generation: SourceGeneration,
    previous: Option<SourceSummary>,
    coordinator: &ProgressCoordinator,
) -> anyhow::Result<IndexCounts> {
    let graph_stage = match &runtime.graph_stage_pool {
        Some(pool) => Some(std::sync::Arc::new(
            axon_graph::stage::GraphStage::begin(
                pool.clone(),
                generation.source_id.clone(),
                generation.generation.clone(),
                input.plan.job_id,
                input.execution.attempt,
            )
            .await?,
        )),
        None => None,
    };
    let input = &SourcePipelineInput {
        graph_stage: graph_stage.clone(),
        ..input.clone()
    };
    let mut artifact_cleanup = ArtifactCleanupGuard::new(
        runtime,
        input.plan.job_id,
        input.execution.attempt,
        generation.source_id.clone(),
        generation.generation.clone(),
    );
    let result = run_created_generation_inner(
        runtime,
        input,
        emitter,
        lease,
        manifest,
        diff,
        generation,
        previous,
        coordinator,
        &mut artifact_cleanup,
    )
    .await;
    if let Err(error) = &result {
        let diagnostic = terminal_source_error(error);
        tracing::warn!(job_id=?input.plan.job_id, code=%diagnostic.code,
            message=%diagnostic.message, cause=?diagnostic.cause,
            "source generation failed before private graph disposal; inspect committed generation and activation receipt before retrying");
    }
    if let Some(stage) = graph_stage {
        if let Err(error) = stage.mark_disposable().await {
            tracing::warn!(job_id=?input.plan.job_id, error=%error,
                "private graph stage remains registered for durable worker disposal");
        }
    }
    let cleanup = artifact_cleanup.finish().await;
    merge_generation_cleanup(result, cleanup)
}

fn merge_generation_cleanup<T>(
    result: anyhow::Result<T>,
    cleanup: Result<(), ApiError>,
) -> anyhow::Result<T> {
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(primary), Ok(())) => Err(primary),
        (Ok(_), Err(cleanup)) => Err(anyhow::Error::new(cleanup)),
        (Err(primary), Err(cleanup)) => Err(primary.context(format!(
            "artifact cleanup handoff also failed: {}",
            cleanup.message
        ))),
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_created_generation_inner(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    emitter: &SourceEventEmitter,
    lease: &LeaseGuard,
    mut manifest: SourceManifest,
    diff: SourceManifestDiff,
    generation: SourceGeneration,
    previous: Option<SourceSummary>,
    coordinator: &ProgressCoordinator,
    artifact_cleanup: &mut ArtifactCleanupGuard,
) -> anyhow::Result<IndexCounts> {
    // Resolve the verified embedding dimensions only when a prepared batch needs vectors.
    let collection = collection_spec(input.collection, runtime.embedding_dimensions);
    output::initialize_durable_export(&input.plan).await?;
    let archive_requested = input.adapter.wants_archive(&input.plan);
    let mut accumulated = setup::initialize_accumulator(runtime, input, &generation).await?;
    let changed_total = diff.added.len().saturating_add(diff.modified.len()) as u64;
    let mut stage = GenerationStageProgress::default();

    coordinator
        .report(
            emitter,
            PipelinePhase::Fetching,
            stage_counts(Some(changed_total), 0, Some(changed_total), 0, None, 0),
            "acquiring changed source items",
        )
        .await;

    process_generation_batches(
        runtime,
        input,
        emitter,
        &generation.generation,
        &collection,
        &diff,
        archive_requested,
        changed_total,
        coordinator,
        &mut stage,
        &mut accumulated,
        artifact_cleanup,
    )
    .await?;

    let mut finalized = accumulated
        .finalize(runtime, input, artifact_cleanup, &mut manifest, diff)
        .await?;
    finalized =
        super::failed_fetches::settle(runtime, input, &mut manifest, finalized, changed_total)
            .await?;

    crate::source::graph::staging::stage_baseline(
        runtime,
        input,
        &generation,
        &manifest,
        &finalized.vectorized.document_statuses,
    )
    .await?;
    if input.graph_stage.is_some() {
        finalized.vectorized.graph_candidates.clear();
        emitter
            .completed(
                PipelinePhase::Upserting,
                "generation graph staging complete",
            )
            .await;
    }

    coordinator
        .report(
            emitter,
            PipelinePhase::Publishing,
            stage_counts(Some(1), 0, None, 0, None, 0),
            "publishing source generation",
        )
        .await;
    let publication_spool = finalized.spool;
    let candidates_already_staged = finalized.candidates_staged;
    let mut candidates = finalized.artifact_candidates;
    let candidate_generation = generation.generation.clone();
    let staged_delivery = stage_candidate_delivery(
        runtime,
        input.plan.job_id,
        input.plan.route.source.source_id.clone(),
        candidate_generation.clone(),
        &mut candidates,
    )
    .await?;
    let mut result = publish_created_generation(
        runtime,
        input,
        emitter,
        lease,
        manifest,
        finalized.diff,
        generation,
        previous,
        collection,
        finalized.vectorized,
        finalized.artifacts,
        finalized.inline,
    )
    .await;
    finish_candidate_delivery(
        runtime,
        input,
        coordinator,
        artifact_cleanup,
        &candidate_generation,
        candidates,
        staged_delivery.is_some() || candidates_already_staged,
        &mut result,
    )
    .await?;
    drop(publication_spool);
    if let Err(error) = super::generation_registry::recover(runtime).await {
        tracing::warn!(error=%error, "generation work receipt reconciliation deferred");
    }
    result
}

async fn finalize_normalized_batch(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    generation: &SourceGenerationId,
    documents: &mut [SourceDocument],
    enrichments: &std::collections::BTreeMap<SourceItemKey, SourceEnrichment>,
) -> anyhow::Result<(
    artifact_candidates::CandidateCollection,
    output::SourceOutput,
)> {
    apply_enrichments(documents, enrichments);
    let candidates =
        artifact_candidates::collect_changed_candidates(input, generation, documents, enrichments)
            .await;
    let clean_output = output::store_clean_outputs(runtime, &input.plan, documents).await?;
    Ok((candidates, clean_output))
}

fn collect_enrichment_outputs(
    enrichments: std::collections::BTreeMap<SourceItemKey, SourceEnrichment>,
    warnings: &mut Vec<SourceWarning>,
) -> Vec<ArtifactRef> {
    let mut artifacts = Vec::new();
    for enrichment in enrichments.into_values() {
        warnings.extend(enrichment.warnings);
        artifacts.extend(enrichment.artifacts);
    }
    artifacts
}

async fn enrich_changed_items(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    emitter: &SourceEventEmitter,
    coordinator: &ProgressCoordinator,
    stage: &mut GenerationStageProgress,
    items: &[AcquiredSourceItem],
    is_final_batch: bool,
) -> anyhow::Result<std::collections::BTreeMap<SourceItemKey, SourceEnrichment>> {
    let total = is_final_batch.then_some(stage.acquired_documents);
    coordinator
        .report(
            emitter,
            PipelinePhase::Enriching,
            stage_counts(total, stage.enriched_items, None, 0, None, 0),
            "enriching acquired source items",
        )
        .await;
    let enrichments = enrich(runtime.enricher.clone(), &input.plan, items).await?;
    stage.enriched_items = stage.enriched_items.saturating_add(items.len() as u64);
    coordinator
        .checkpoint(
            PipelinePhase::Enriching,
            stage_counts(total, stage.enriched_items, None, 0, None, 0),
            "enriched acquired source items",
        )
        .await;
    Ok(enrichments)
}

#[allow(clippy::too_many_arguments)]
async fn publish_created_generation(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    emitter: &SourceEventEmitter,
    lease: &LeaseGuard,
    manifest: SourceManifest,
    diff: SourceManifestDiff,
    generation: SourceGeneration,
    previous: Option<SourceSummary>,
    collection: CollectionSpec,
    vectorized: vectorize::VectorizeResult,
    artifacts: Vec<ArtifactRef>,
    inline: Option<InlineSourceResult>,
) -> anyhow::Result<IndexCounts> {
    let finalizer = runtime
        .ledger
        .acquire_lease(LeaseRequest {
            lease_key: format!("publication:{}", generation.source_id.0),
            owner_id: input.owner_id.to_string(),
            ttl_seconds: SOURCE_LEASE_TTL_SECONDS,
            job_id: Some(input.plan.job_id),
            metadata: MetadataMap::new(),
        })
        .await?
        .ok_or_else(|| anyhow::anyhow!("source publication finalizer is already leased"))?;
    let result = super::lease_heartbeat::maintain(
        runtime.ledger.clone(),
        &finalizer,
        SOURCE_LEASE_TTL_SECONDS,
        input.execution.cancellation.clone(),
        publish_created_generation_under_finalizer(
            runtime, input, emitter, lease, manifest, diff, generation, previous, collection,
            vectorized, artifacts, inline,
        ),
    )
    .await;
    let release = runtime
        .ledger
        .release_lease(finalizer.lease_id, input.owner_id.to_string())
        .await;
    match (result, release) {
        (Ok(mut counts), Ok(())) => {
            if counts
                .warnings
                .iter()
                .any(SourceWarning::degrades_completion)
            {
                super::persist_degraded_summary(runtime, &mut counts).await;
            }
            Ok(counts)
        }
        (Err(err), Ok(())) => Err(err),
        (Ok(mut counts), Err(err)) => {
            counts.warnings.push(post_publish_warning(
                "source.publish.finalizer_release_deferred",
                format!(
                    "generation {} was published, but releasing the publication finalizer failed: {err}",
                    counts.generation.0
                ),
            ));
            super::persist_degraded_summary(runtime, &mut counts).await;
            Ok(counts)
        }
        (Err(err), Err(release_err)) => Err(err.context(format!(
            "source publication finalizer release also failed: {release_err}"
        ))),
    }
}

#[allow(clippy::too_many_arguments)]
async fn publish_created_generation_under_finalizer(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    emitter: &SourceEventEmitter,
    lease: &LeaseGuard,
    mut manifest: SourceManifest,
    diff: SourceManifestDiff,
    generation: SourceGeneration,
    previous: Option<SourceSummary>,
    collection: CollectionSpec,
    mut vectorized: vectorize::VectorizeResult,
    artifacts: Vec<ArtifactRef>,
    inline: Option<InlineSourceResult>,
) -> anyhow::Result<IndexCounts> {
    publish::ensure_lease(runtime.ledger.as_ref(), input, lease).await?;
    let (counts, retained_statuses) =
        super::retention::carry_and_count(runtime.ledger.as_ref(), &manifest, &diff, &vectorized)
            .await?;
    let previous_vectors_empty = record_vector_emptiness(
        runtime,
        input,
        &generation,
        &diff,
        &mut manifest,
        vectorized.points_written,
    )
    .await?;
    let generation = publish::complete_generation(
        runtime.ledger.as_ref(),
        generation,
        &diff,
        manifest.items.len() as u64,
        &vectorized,
    )
    .await?;
    let publish_outcome = publish::publish(
        runtime,
        input,
        &collection,
        &generation,
        &diff,
        &retained_statuses,
        input.plan.request.embed && (vectorized.points_written > 0 || !previous_vectors_empty),
        vectorized.points_written,
    )
    .await?;
    vectorized.warnings.extend(publish_outcome.warnings);
    let published = publish_outcome.generation;
    if let Err(error) = runtime
        .ledger
        .publish_document_statuses(
            manifest.source_id.clone(),
            published.generation.clone(),
            timestamp(),
        )
        .await
    {
        vectorized.warnings.push(post_publish_warning(
            "source.publish.document_status_deferred",
            format!(
                "generation {} was published, but persisting published document statuses failed: {error}",
                published.generation.0
            ),
        ));
    }
    if let Err(error) = runtime
        .ledger
        .upsert_source(metadata::source_summary(
            input,
            super::successful_status(&vectorized.warnings),
            counts,
            previous.as_ref(),
        ))
        .await
    {
        vectorized.warnings.push(post_publish_warning(
            "source.publish.summary_deferred",
            format!(
                "generation {} was published, but persisting the source summary failed: {error}",
                published.generation.0
            ),
        ));
    }
    source_progress::published(
        emitter,
        &published.generation,
        manifest.items.len() as u64,
        &vectorized.warnings,
        vectorized.documents_prepared,
        vectorized.chunks_prepared,
    )
    .await;
    let items_discovered = manifest.items.len() as u64;
    let source_id = manifest.source_id.clone();
    Ok(IndexCounts {
        documents_skipped: vectorized.documents_skipped,
        job_id: input.plan.job_id,
        source_id,
        generation: published.generation,
        items_discovered,
        documents_prepared: vectorized.documents_prepared,
        chunks_prepared: vectorized.chunks_prepared,
        vector_points_written: vectorized.points_written,
        removed: diff.counts.removed,
        published_manifest: Some(manifest),
        graph_candidates: vectorized.graph_candidates,
        warnings: vectorized.warnings,
        artifacts,
        inline,
    })
}

async fn record_vector_emptiness(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    generation: &SourceGeneration,
    diff: &SourceManifestDiff,
    manifest: &mut SourceManifest,
    points_written: u64,
) -> anyhow::Result<bool> {
    // Source summaries can lag publication. Only committed generation metadata
    // can prove there was no vector output to carry forward or retire.
    const EMPTY_VECTORS_KEY: &str = "axon.vector_output_empty";
    let previous_vectors_empty = match generation.previous_generation.as_ref() {
        None => true,
        Some(previous_generation) => runtime
            .ledger
            .get_manifest_metadata(generation.source_id.clone(), previous_generation.clone())
            .await?
            .is_some_and(|metadata| {
                metadata
                    .get(EMPTY_VECTORS_KEY)
                    .and_then(serde_json::Value::as_bool)
                    == Some(true)
            }),
    };
    let current_vectors_empty = points_written == 0
        && (previous_vectors_empty || (input.plan.request.embed && diff.unchanged.is_empty()));
    manifest.metadata.insert(
        EMPTY_VECTORS_KEY.to_owned(),
        serde_json::json!(current_vectors_empty),
    );
    runtime.ledger.put_manifest_ref(manifest).await?;

    Ok(previous_vectors_empty)
}

fn post_publish_warning(code: &str, message: String) -> SourceWarning {
    SourceWarning {
        code: code.to_string(),
        severity: Severity::Warning,
        message,
        source_item_key: None,
        retryable: true,
    }
}

#[cfg(test)]
#[path = "created_generation_tests.rs"]
mod tests;
