//! Map listings of a source that already has indexed pages.
use super::*;

/// Publishing a map over indexed pages would drop those pages. Record the
/// listing on a completed generation that is never published, and leave the
/// committed one alone. Returns `None` when the map has nothing to protect.
pub(super) async fn record_beside_index(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    manifest: &SourceManifest,
    diff: &SourceManifestDiff,
    previous: Option<&SourceSummary>,
) -> anyhow::Result<Option<IndexCounts>> {
    if input.plan.route.scope != SourceScope::Map {
        return Ok(None);
    }
    let Some(committed) = diff.previous_generation.clone() else {
        return Ok(None);
    };
    let indexed = runtime
        .ledger
        .get_manifest(manifest.source_id.clone(), committed)
        .await?
        .is_some_and(|committed| committed.scope != SourceScope::Map);
    if !indexed {
        return Ok(None);
    }
    let generation = runtime
        .ledger
        .create_generation(manifest.source_id.clone())
        .await?;
    let mut listing = manifest.clone();
    listing.generation = generation.generation.clone();
    if let Err(error) = runtime.ledger.put_manifest_ref(&listing).await {
        runtime.ledger.fail_generation(generation).await?;
        return Err(error.into());
    }
    let generation = publish::complete_generation(
        runtime.ledger.as_ref(),
        generation,
        diff,
        listing.items.len() as u64,
        &vectorize::VectorizeResult::default(),
    )
    .await?;
    // Starting the run marked the source as running; it is as indexed as before.
    if let Some(previous) = previous {
        runtime
            .ledger
            .upsert_source(SourceSummary {
                last_job_id: Some(input.plan.job_id),
                ..previous.clone()
            })
            .await?;
    }
    Ok(Some(IndexCounts {
        documents_skipped: 0,
        job_id: input.plan.job_id,
        source_id: listing.source_id.clone(),
        generation: generation.generation,
        items_discovered: listing.items.len() as u64,
        documents_prepared: 0,
        chunks_prepared: 0,
        vector_points_written: 0,
        removed: 0,
        published_manifest: None,
        graph_candidates: Vec::new(),
        warnings: Vec::new(),
        artifacts: Vec::new(),
        inline: None,
    }))
}
