//! Settle changed web pages whose fetch failed, before the generation publishes.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// A failed page fetch leaves a warning but no document status. Keep the
/// committed copy of a known page while the processing configuration still
/// matches, and leave a never-indexed page out of the inventory so the next
/// crawl adds it. A known page whose old copy cannot be kept is removed when
/// its failure is final; a failure that may pass stops the run instead.
/// `attempted` counts the changed items this run tried to acquire.
pub(super) async fn settle(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    manifest: &mut SourceManifest,
    mut finalized: generation_state::FinalizedGeneration,
    attempted: u64,
) -> anyhow::Result<generation_state::FinalizedGeneration> {
    let warnings = &finalized.vectorized.warnings;
    let item_keys = |manifest: &SourceManifest| -> BTreeSet<_> {
        let items = manifest.items.iter();
        items.map(|item| item.source_item_key.clone()).collect()
    };
    let listed = item_keys(manifest);
    let carried;
    (finalized.diff, carried) = carry_or_drop(
        runtime,
        input,
        manifest,
        finalized.diff,
        warnings,
        attempted,
    )
    .await?;
    let kept = item_keys(manifest);
    let removed: BTreeSet<_> = finalized
        .diff
        .removed
        .iter()
        .map(|item| item.source_item_key.clone())
        .collect();
    for warning in &mut finalized.vectorized.warnings {
        let Some(key) = &warning.source_item_key else {
            continue;
        };
        if carried.contains(key) {
            warning
                .message
                .push_str("; kept the previously indexed copy, which may be out of date");
        } else if removed.contains(key) {
            warning
                .message
                .push_str("; its indexed copy was removed, because it cannot be reprocessed");
        } else if listed.contains(key) && !kept.contains(key) {
            warning
                .message
                .push_str("; left this page out of the index, the next crawl tries it again");
        }
    }
    refresh_inventory::validate_rebuilt(runtime.ledger.as_ref(), manifest, &carried).await?;
    Ok(finalized)
}

/// Returns the adjusted diff and the keys carried from the previous generation.
async fn carry_or_drop(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    manifest: &mut SourceManifest,
    diff: SourceManifestDiff,
    warnings: &[SourceWarning],
    attempted: u64,
) -> anyhow::Result<(SourceManifestDiff, BTreeSet<SourceItemKey>)> {
    if input.adapter.reuse_policy() != axon_adapters::ReusePolicy::ConditionalRequest
        || input.plan.route.scope == SourceScope::Map
    {
        return Ok((diff, BTreeSet::new()));
    }
    let warned: BTreeMap<_, _> = warnings
        .iter()
        .filter_map(|warning| Some((warning.source_item_key.as_ref()?, warning)))
        .collect();
    let candidates: Vec<_> = diff
        .added
        .iter()
        .chain(&diff.modified)
        .map(|item| item.source_item_key.clone())
        .filter(|key| warned.contains_key(key))
        .collect();
    let mut rows = BTreeMap::<_, Vec<_>>::new();
    for status in runtime
        .ledger
        .document_statuses_for_items(manifest.source_id.clone(), candidates.clone())
        .await?
    {
        rows.entry(status.source_item_key.clone())
            .or_default()
            .push(status);
    }
    let failed: Vec<_> = candidates
        .into_iter()
        .filter(|key| {
            !rows.get(key).is_some_and(|rows| {
                rows.iter()
                    .any(|row| row.generation.as_ref() == Some(&manifest.generation))
            })
        })
        .collect();
    if failed.is_empty() {
        return Ok((diff, BTreeSet::new()));
    }
    // Pages listed by a map were never indexed, so there is nothing to carry.
    let previous = match diff.previous_generation.clone() {
        Some(generation) => runtime
            .ledger
            .get_manifest(manifest.source_id.clone(), generation)
            .await?
            .filter(|previous| previous.scope != SourceScope::Map),
        None => None,
    };
    let compatible = previous.as_ref().is_some_and(|previous| {
        publication_config_metadata_matches(
            &previous.metadata,
            &retention::processing_identity(runtime, input),
        )
    });
    let committed: BTreeMap<_, _> = previous
        .into_iter()
        .flat_map(|previous| previous.items)
        .map(|item| (item.source_item_key.clone(), item))
        .collect();
    let mut carried = BTreeMap::new();
    let mut dropped = BTreeSet::new();
    for key in &failed {
        let Some(item) = committed.get(key) else {
            dropped.insert(key.clone());
            continue;
        };
        let intact = compatible
            && rows.get(key).is_some_and(|rows| {
                diff.previous_generation.as_ref().is_some_and(|generation| {
                    rows.iter().all(|row| retention::eligible(row, generation))
                })
            });
        if !intact {
            if warned[key].retryable {
                return Err(refresh_inventory::inventory_incomplete(manifest, key));
            }
            dropped.insert(key.clone());
            continue;
        }
        carried.insert(key.clone(), item.clone());
    }
    if let Some(first) = failed.first()
        && failed.len() as u64 == attempted
    {
        return Err(ApiError::new(
            "source.acquire.all_items_failed",
            ErrorStage::Fetching,
            format!(
                "none of the {attempted} attempted pages could be fetched (first failure: {}: {}); check that the site is reachable and retry; any committed generation is unchanged",
                warned[first].code, warned[first].message
            ),
        )
        .with_source_id(manifest.source_id.0.clone())
        .with_source_item_key(first.0.clone())
        .into());
    }

    let keys = carried.keys().cloned().collect();
    let mut diff = reuse::apply_reused_items(diff, &keys);
    for items in [&mut diff.added, &mut diff.modified, &mut manifest.items] {
        items.retain(|item| !dropped.contains(&item.source_item_key));
    }
    // A dropped page that was never indexed has nothing to remove.
    let removed = dropped.iter().filter_map(|key| committed.get(key).cloned());
    diff.removed.extend(removed);
    diff.counts.removed = diff.removed.len() as u64;
    diff.counts.added = diff.added.len() as u64;
    diff.counts.modified = diff.modified.len() as u64;
    // The committed entry still describes the carried output; the entry from
    // this run's discovery does not.
    for item in diff.unchanged.iter_mut().chain(&mut manifest.items) {
        if let Some(committed) = carried.get(&item.source_item_key) {
            *item = committed.clone();
        }
    }
    Ok((diff, keys))
}
