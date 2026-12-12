//! Pipeline command module: TOML-defined multi-step agent workflows.

use miette::Result;

use crate::cli::PipelineCommands;
use crate::context::current_context;

pub(crate) mod audit;
mod canary;
mod definition;
mod findings;
mod gates;
mod gates_display;
mod gates_distinct_tester;
mod gates_review;
mod gates_skips;
mod gates_verify;
pub(crate) mod levels;
mod metrics;
mod model;
pub(crate) mod orchestration;
mod queries;
mod setup;
mod severity_audit;
mod typesafe;
mod verify;

pub(crate) use canary::DEFAULT_P;

#[cfg(test)]
mod tests_audit;
#[cfg(test)]
mod tests_canary;
#[cfg(test)]
mod tests_claim_recheck;
#[cfg(test)]
mod tests_coverage_oracle;
#[cfg(test)]
mod tests_definition;
#[cfg(test)]
mod tests_evidence;
#[cfg(test)]
mod tests_findings;
#[cfg(test)]
mod tests_gates;
#[cfg(test)]
mod tests_gates_review;
#[cfg(test)]
mod tests_levels;
#[cfg(test)]
mod tests_locks;
#[cfg(test)]
mod tests_metrics;
#[cfg(test)]
mod tests_overlap;
#[cfg(test)]
mod tests_risk;
#[cfg(test)]
mod tests_severity_audit;
#[cfg(test)]
mod tests_typesafe;

// Re-export public items that other modules reference
pub use definition::load_pipeline_toml;
pub use model::{
    ApprovalGate, ArtifactLock, BypassEntry, OracleGate, PipelineDefinition,
    PipelineMetadataSection, PipelineRun, PipelineStep, ProceduralGate, StepGate, StructuralGate,
    ValidationIssue, ValidationLevel, VerifyGate,
};
pub(crate) use orchestration::{
    clear_complete_pipeline_run, find_stale_runs, pipeline_current_status, run_is_incomplete,
    stale_threshold_days,
};
pub use verify::{artifact_hash, read_artifact_lock, render_prompt, write_artifact_lock};

pub fn run(cmd: PipelineCommands) -> Result<()> {
    match cmd {
        PipelineCommands::Status => cmd_status(),
        PipelineCommands::List => queries::cmd_list(),
        PipelineCommands::Init { name } => setup::cmd_init(&name),
        PipelineCommands::Start { name, topic, epic } => {
            orchestration::cmd_start(&name, topic.as_deref(), epic.as_deref())
        }
        PipelineCommands::Next => orchestration::cmd_next(),
        PipelineCommands::Current { json } => queries::cmd_current(json),
        PipelineCommands::Suggest { description } => queries::cmd_suggest(description.as_deref()),
        PipelineCommands::Approve => orchestration::cmd_approve(),
        PipelineCommands::Gc { yes } => orchestration::cmd_gc(yes),
        PipelineCommands::Preflight => orchestration::cmd_preflight(),
        PipelineCommands::Wait { pr, timeout } => orchestration::cmd_wait(&pr, timeout),
        PipelineCommands::Spawn {
            name,
            prompt,
            budget,
            lane,
            model,
        } => orchestration::cmd_spawn(orchestration::SpawnRequest {
            name,
            prompt,
            budget_minutes: budget,
            lane,
            model,
        }),
        PipelineCommands::SpawnStatus { name } => orchestration::cmd_spawn_status(name.as_deref()),
        PipelineCommands::SpawnResume { name, followup } => {
            orchestration::cmd_spawn_resume(&name, followup.as_deref())
        }
        PipelineCommands::Show { name } => queries::cmd_show(&name),
        PipelineCommands::CanaryPrepare { diff, p, name } => {
            canary::cmd_canary_prepare(diff, p, name)
        }
        PipelineCommands::Metrics { json, window } => metrics::cmd_metrics(json, window),
        PipelineCommands::MetricsRefresh => metrics::cmd_metrics_refresh(),
        PipelineCommands::Gates { name, step } => {
            queries::cmd_gates(name.as_deref(), step.as_deref())
        }
        PipelineCommands::Check { oracle } => queries::cmd_check(oracle.as_deref()),
        PipelineCommands::Validate { name } => queries::cmd_validate(name.as_deref()),
        PipelineCommands::Bypass { reason } => orchestration::cmd_bypass(&reason),
        PipelineCommands::Lock => orchestration::cmd_lock(),
        PipelineCommands::Verify => verify::cmd_verify(),
    }
}

// ─── status ──────────────────────────────────────────────────────────────────

fn cmd_status() -> Result<()> {
    queries::cmd_current(current_context().json)
}
