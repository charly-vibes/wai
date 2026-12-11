//! Purpose: review-tier procedural gate checks (wai-vqd8.26).
//! Responsibilities: step-review presence/severity checks, resolved-review
//! severity-maxima checks, and the dispatch wrapper used by `evaluate_gates`.
//! Rationale: split out of `gates.rs` to keep each file within the repo's
//! 1000-line file limit and the 60-line function limit.

use std::path::Path;

use super::gates::{ArtifactInfo, collect_artifacts_from_project, find_step_artifacts};
use crate::commands::pipeline::{PipelineRun, PipelineStep, ProceduralGate};

/// Review-tier procedural failures: dispatches `require_step_review` /
/// `require_resolved_review` in gate order; empty when neither applies or
/// both pass.
pub(super) fn review_gate_failures(
    pg: &ProceduralGate,
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Vec<String> {
    if pg.require_step_review {
        let step_artifacts = find_step_artifacts(project_root, &run.run_id, &step.id);
        let step_failures = step_review_failures(pg, step, &step_artifacts);
        if !step_failures.is_empty() {
            return step_failures;
        }
    }
    if pg.require_resolved_review {
        return resolved_review_failures(pg, step, run, project_root);
    }
    Vec::new()
}

/// Tier 2 — procedural (step review, wai-vqd8.26): at least one review
/// artifact must be tagged with this run and step, and every such review must
/// declare an explicit `severity:` frontmatter — a missing severity is a
/// failure naming the artifact, never parsed as zero findings. Severity
/// maxima, when configured, are evaluated over the step's own review
/// artifacts.
pub(super) fn step_review_failures(
    pg: &ProceduralGate,
    step: &PipelineStep,
    step_artifacts: &[ArtifactInfo],
) -> Vec<String> {
    let mut failures = Vec::new();
    let reviews: Vec<_> = step_artifacts
        .iter()
        .filter(|a| a.artifact_type == "review")
        .collect();
    if reviews.is_empty() {
        failures.push(format!(
            "Step '{}' requires a review artifact tagged with this run and step (pipeline-step:{}). None found.",
            step.id, step.id
        ));
    }
    for review in &reviews {
        if !review.severity_declared {
            failures.push(format!(
                "Review artifact '{}' does not declare a `severity:` frontmatter; it must declare its finding counts explicitly.",
                review.filename
            ));
        }
        failures.extend(check_review_maxima(pg, review));
    }
    failures
}

/// Tier 2 — procedural (resolved review, wai-vqd8.26): the latest review of
/// the run — a review tagged with this step if one exists, else the latest
/// review of the run — must stay within the configured severity maxima. No
/// review artifact for the run at this point is a failure.
pub(super) fn resolved_review_failures(
    pg: &ProceduralGate,
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Vec<String> {
    let candidates = find_step_artifacts(project_root, &run.run_id, &step.id)
        .into_iter()
        .filter(|a| a.artifact_type == "review")
        .collect::<Vec<_>>();
    let candidates = if candidates.is_empty() {
        find_run_reviews(project_root, &run.run_id)
    } else {
        candidates
    };
    let Some(review) = candidates
        .iter()
        .max_by(|a, b| a.created_at.cmp(&b.created_at))
    else {
        return vec![format!(
            "Step '{}' requires a review of the run (tag: pipeline-run:{}). None found.",
            step.id, run.run_id
        )];
    };
    check_review_maxima(pg, review)
}

/// Shared severity-maxima check for the review-tier procedural gates.
fn check_review_maxima(pg: &ProceduralGate, review: &ArtifactInfo) -> Vec<String> {
    let over = |actual: u32, max: Option<u32>, kind: &str| {
        max.filter(|&m| actual > m).map(|m| {
            format!(
                "Review of '{}' has {} {} findings (max: {}).",
                review.filename, actual, kind, m
            )
        })
    };
    over(review.severity_critical, pg.max_critical, "critical")
        .into_iter()
        .chain(over(review.severity_high, pg.max_high, "high"))
        .collect()
}

/// Find all review artifacts in any project tagged with the given run ID,
/// regardless of step.
fn find_run_reviews(project_root: &Path, run_id: &str) -> Vec<ArtifactInfo> {
    let projects = crate::config::projects_dir(project_root);
    let run_tag = format!("pipeline-run:{}", run_id);
    let mut artifacts = Vec::new();
    let Ok(entries) = std::fs::read_dir(&projects) else {
        return artifacts;
    };
    for entry in entries.flatten() {
        let project_dir = entry.path();
        if project_dir.is_dir() {
            collect_artifacts_from_project(&project_dir, &run_tag, None, &mut artifacts);
        }
    }
    artifacts.retain(|a| a.artifact_type == "review");
    artifacts
}
