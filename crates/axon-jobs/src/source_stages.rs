//! The stages of a `JobKind::Source` job.

use axon_api::source::{JobStagePlan, PipelinePhase, StageApplicability, StageSkipReason};

/// Every stage a source job can reach. Each path that creates a source job must
/// persist these: provider reservations reference their stage row, so a job
/// created without them fails its first reservation with a foreign key error.
pub fn source_stage_plan(embed: bool) -> Vec<JobStagePlan> {
    let changed = |phase| {
        JobStagePlan::conditional(
            phase,
            StageApplicability::WhenChanged,
            vec![StageSkipReason::NoChanges, StageSkipReason::NotApplicable],
        )
    };
    let mut stages = vec![
        JobStagePlan::required(PipelinePhase::Leasing),
        JobStagePlan::required(PipelinePhase::Discovering),
        JobStagePlan::required(PipelinePhase::Diffing),
        changed(PipelinePhase::Fetching),
        changed(PipelinePhase::Enriching),
        changed(PipelinePhase::Normalizing),
        changed(PipelinePhase::Parsing),
        changed(PipelinePhase::Preparing),
        changed(PipelinePhase::Batching),
    ];
    let embedding_applicability = if embed {
        StageApplicability::WhenChanged
    } else {
        StageApplicability::WhenEmbedding
    };
    let embedding_skips = if embed {
        vec![StageSkipReason::NoChanges, StageSkipReason::EmptyInput]
    } else {
        vec![StageSkipReason::Disabled]
    };
    for phase in [
        PipelinePhase::Embedding,
        PipelinePhase::Vectorizing,
        PipelinePhase::Upserting,
    ] {
        stages.push(JobStagePlan::conditional(
            phase,
            embedding_applicability,
            embedding_skips.clone(),
        ));
    }
    stages.extend([
        changed(PipelinePhase::Graphing),
        JobStagePlan::required(PipelinePhase::Publishing),
        JobStagePlan::conditional(
            PipelinePhase::Cleaning,
            StageApplicability::Optional,
            vec![StageSkipReason::NoChanges, StageSkipReason::NotApplicable],
        ),
    ]);
    stages
}
