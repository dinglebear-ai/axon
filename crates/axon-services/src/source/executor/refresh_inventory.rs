//! Rebuild known HTTP inventory without treating discovery gaps as deletions.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const REBUILD_KEY: &str = "axon_refresh_rebuild_inventory";

pub(super) async fn prepare(
    runtime: &TargetLocalSourceRuntime,
    input: &SourcePipelineInput<'_>,
    manifest: &mut SourceManifest,
    diff: &mut SourceManifestDiff,
    unvisited: &BTreeSet<SourceItemKey>,
    warnings: &mut Vec<SourceWarning>,
) -> anyhow::Result<bool> {
    let compatible = match diff.previous_generation.as_ref() {
        Some(generation) => runtime
            .ledger
            .get_manifest_metadata(manifest.source_id.clone(), generation.clone())
            .await?
            .is_some_and(|metadata| {
                publication_config_metadata_matches(
                    &metadata,
                    &retention::processing_identity(runtime, input),
                )
            }),
        None => false,
    };
    let rebuilding = rebuild_retained(input, manifest, diff, unvisited, compatible, warnings)?;
    anyhow::ensure!(
        compatible || diff.previous_generation.is_none() || unvisited.is_empty() || rebuilding,
        "partial refresh cannot change processing configuration; complete refresh required"
    );
    // Any known web page can be fetched on its own, so an unvisited one is
    // refetched when its committed output cannot be verified, and otherwise
    // carried instead of being forced past the item limit.
    let refetchable =
        input.adapter.reuse_policy() == axon_adapters::ReusePolicy::ConditionalRequest;
    let none = BTreeSet::new();
    let (must_verify, carried) = if refetchable {
        (&none, unvisited)
    } else {
        (unvisited, &none)
    };
    if !rebuilding {
        retention::validate_retained(runtime.ledger.as_ref(), diff, must_verify).await?;
        for item in &mut diff.modified {
            if unvisited.contains(&item.source_item_key) {
                forget_committed_output(item);
            }
        }
    }
    if !compatible || input.plan.request.refresh == SourceRefreshPolicy::Force {
        force_publication_refresh(diff, carried);
    }
    // Unverified pages were added after discovery applied the limit.
    let fetches = (diff.added.len() + diff.modified.len()) as u64;
    if let Some(limit) = input.plan.limits.effective.max_items
        && fetches > limit
        && diff
            .modified
            .iter()
            .any(|item| carried.contains(&item.source_item_key))
    {
        return Err(inventory_limit(manifest, limit));
    }
    Ok(compatible)
}

pub(super) fn rebuild_retained(
    input: &SourcePipelineInput<'_>,
    manifest: &mut SourceManifest,
    diff: &mut SourceManifestDiff,
    unvisited: &BTreeSet<SourceItemKey>,
    compatible: bool,
    warnings: &mut Vec<SourceWarning>,
) -> anyhow::Result<bool> {
    manifest.metadata.remove(REBUILD_KEY);
    if unvisited.is_empty()
        || input.adapter.reuse_policy() != axon_adapters::ReusePolicy::ConditionalRequest
        || (compatible
            && (input.plan.request.refresh != SourceRefreshPolicy::Force
                || input.plan.route.scope == SourceScope::Page))
    {
        return Ok(false);
    }
    let required = manifest.items.len() as u64;
    if let Some(limit) = input.plan.limits.effective.max_items
        && required > limit
    {
        // The committed output still matches this configuration: refresh what
        // the limit allows and carry the rest.
        if compatible {
            let carried = unvisited.len() as u64;
            warnings.push(limit_reached_warning(
                Severity::Warning,
                format!(
                    "forced refresh covers {} pages and carries {carried} known pages unchanged because of the {limit}-item limit; raise max_items/max_pages to at least {required} to refresh them all",
                    required - carried
                ),
            ));
            return Ok(false);
        }
        return Err(inventory_limit(manifest, limit));
    }
    // Reacquire every known item under one policy. Never carry old prepared
    // output into a generation with different processing settings.
    force_publication_refresh(diff, &BTreeSet::new());
    diff.modified.iter_mut().for_each(forget_committed_output);
    manifest.metadata.insert(REBUILD_KEY.into(), true.into());
    tracing::info!(source_id = %manifest.source_id.0, known_items = required,
        retained_items = unvisited.len(), config_compatible = compatible,
        refresh = ?input.plan.request.refresh, "reprocessing retained HTTP source inventory");
    Ok(true)
}

/// These keys point at the old generation's ledger-owned output. Acquisition
/// metadata must not copy them into newly normalized vector payloads.
fn forget_committed_output(item: &mut ManifestItem) {
    item.metadata
        .remove(crate::source::output::CACHE_KEY_METADATA_KEY);
    item.metadata
        .remove(crate::source::output::ARTIFACT_METADATA_KEY);
}

pub(super) fn inventory_incomplete(
    manifest: &SourceManifest,
    key: &SourceItemKey,
) -> anyhow::Error {
    ApiError::new(
        "source.refresh.inventory_incomplete",
        ErrorStage::Publishing,
        "retained page could not be reprocessed; inspect acquisition errors and retry after recovery; the committed generation is unchanged",
    )
    .with_source_id(manifest.source_id.0.clone())
    .with_source_item_key(key.0.clone())
    .into()
}

fn inventory_limit(manifest: &SourceManifest, limit: u64) -> anyhow::Error {
    let required = manifest.items.len();
    ApiError::new(
        "source.refresh.inventory_limit",
        ErrorStage::Diffing,
        format!(
            "refresh must reprocess {required} known pages, exceeding the {limit}-item limit; raise max_items/max_pages to at least {required} or unset the limit and retry; the committed generation is unchanged"
        ),
    )
    .with_source_id(manifest.source_id.0.clone())
    .with_context("required_items", required.to_string())
    .with_context("max_items", limit.to_string())
    .into()
}

/// `carried` pages keep their committed output, which `failed_fetches` verified.
pub(super) async fn validate_rebuilt(
    ledger: &dyn LedgerStore,
    manifest: &SourceManifest,
    carried: &BTreeSet<SourceItemKey>,
) -> anyhow::Result<()> {
    if manifest
        .metadata
        .get(REBUILD_KEY)
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Ok(());
    }
    let keys = manifest
        .items
        .iter()
        .map(|item| item.source_item_key.clone())
        .collect();
    let statuses = ledger
        .document_statuses_for_items(manifest.source_id.clone(), keys)
        .await?;
    let mut eligible_by_item = BTreeMap::new();
    for status in statuses {
        let eligible = retention::eligible(&status, &manifest.generation);
        eligible_by_item
            .entry(status.source_item_key)
            .and_modify(|all_eligible| *all_eligible &= eligible)
            .or_insert(eligible);
    }
    for item in &manifest.items {
        if !carried.contains(&item.source_item_key)
            && eligible_by_item.get(&item.source_item_key) != Some(&true)
        {
            return Err(inventory_incomplete(manifest, &item.source_item_key));
        }
    }
    Ok(())
}
