//! Read-only sizing of a prune selector, and the warnings that explain an
//! empty plan: what was looked up, and where.
use super::*;

/// What a selector resolves to before the planner turns it into steps.
pub(super) struct ScopeEstimate {
    pub(super) estimate: PruneEstimate,
    /// Committed generation observed for a source-wide plan.
    pub(super) source_fence: Option<SourceGenerationId>,
    /// Collection the points were counted in and the plan will delete from.
    pub(super) collection: String,
    pub(super) warnings: Vec<SourceWarning>,
}

impl ScopeEstimate {
    fn empty(collection: String) -> Self {
        Self {
            estimate: PruneEstimate::default(),
            source_fence: None,
            collection,
            warnings: Vec::new(),
        }
    }

    fn warn(mut self, code: &str, message: String, retryable: bool) -> Self {
        self.warnings.push(SourceWarning {
            code: code.to_string(),
            severity: Severity::Warning,
            message: axon_core::redact::public_diagnostic_text(&message, 4096),
            source_item_key: None,
            retryable,
        });
        self
    }

    /// Record a point count, explaining a zero or a failed lookup.
    fn counted(mut self, count: axon_vectors::store::Result<u64>, scope: &str) -> Self {
        match count {
            Ok(0) => {
                let message = format!(
                    "no vector points in collection '{}' match {scope}",
                    self.collection
                );
                self.warn("prune.no_matching_points", message, false)
            }
            Ok(points) => {
                self.estimate.vector_points = points;
                self
            }
            Err(error) => {
                let message = format!(
                    "could not count {scope} in collection '{}': {}",
                    self.collection, error.message
                );
                self.warn("prune.estimate_failed", message, error.retryable)
            }
        }
    }
}

pub(super) async fn estimate_scope(
    ctx: &ServiceContext,
    selector: &PruneSelector,
) -> ScopeEstimate {
    let scope = ScopeEstimate::empty(ctx.cfg().collection.clone());
    match selector {
        PruneSelector::Collection { collection } => {
            let scope = ScopeEstimate::empty(collection.clone());
            let count = count_collection(ctx, collection).await;
            scope.counted(count, "the whole collection")
        }
        PruneSelector::Source { source_id } => estimate_source(ctx, scope, source_id, None).await,
        PruneSelector::Generation {
            source_id,
            generation,
        } => estimate_source(ctx, scope, source_id, Some(generation)).await,
        // Rejected by this facade; `warn_if_unsupported` explains why.
        _ => scope,
    }
}

/// Size a source or one of its generations in the collection that generation
/// was written to, falling back to the configured one when none was recorded.
async fn estimate_source(
    ctx: &ServiceContext,
    mut scope: ScopeEstimate,
    source_id: &SourceId,
    requested: Option<&SourceGenerationId>,
) -> ScopeEstimate {
    let id = &source_id.0;
    let Some(ledger) = ledger_for_context(ctx) else {
        let message = format!("no source ledger is available to look up source id '{id}'");
        return scope.warn("prune.ledger_unavailable", message, false);
    };
    let lookup = async {
        let known = ledger.get_source(source_id.clone()).await?.is_some();
        let generation = match requested {
            Some(generation) => Some(generation.clone()),
            None => ledger.committed_generation(source_id.clone()).await?,
        };
        let metadata = match &generation {
            Some(generation) => {
                ledger
                    .get_manifest_metadata(source_id.clone(), generation.clone())
                    .await?
            }
            None => None,
        };
        Ok::<_, axon_error::ApiError>((known, generation, metadata))
    };
    let (known, generation, metadata) = match lookup.await {
        Ok(found) => found,
        Err(error) => {
            let message = format!(
                "ledger lookup for source id '{id}' failed: {}",
                error.message
            );
            return scope.warn("prune.ledger_lookup_failed", message, error.retryable);
        }
    };
    if !known {
        let message = format!(
            "no source has the id '{id}'; prune takes the `source_id` from a completed index \
             result, not a URL or path"
        );
        scope = scope.warn("prune.source_not_found", message, false);
    }
    let Some(generation) = generation else {
        if !known {
            return scope;
        }
        let message = format!("source '{id}' has no committed generation to prune");
        return scope.warn("prune.no_committed_generation", message, false);
    };
    if let Some(recorded) = metadata
        .as_ref()
        .and_then(|m| m.get(axon_ledger::GENERATION_VECTOR_COLLECTION_METADATA_KEY))
        .and_then(|v| v.as_str())
    {
        scope.collection = recorded.to_string();
    }
    let (selector, label) = if requested.is_some() {
        let label = format!("source '{id}' generation '{}'", generation.0);
        let selector = VectorDeleteSelector::Generation {
            collection: scope.collection.clone(),
            source_id: source_id.clone(),
            generation,
        };
        (selector, label)
    } else {
        scope.source_fence = Some(generation.clone());
        let selector = VectorDeleteSelector::Source {
            collection: scope.collection.clone(),
            source_id: source_id.clone(),
            generation: Some(generation),
        };
        (selector, format!("source '{id}'"))
    };
    let count = count_matching(ctx, &selector).await;
    if requested.is_some() && count.is_ok() {
        scope.estimate.ledger_generations = 1;
    }
    scope.counted(count, &label)
}
