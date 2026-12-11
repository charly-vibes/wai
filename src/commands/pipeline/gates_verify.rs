//! Purpose: verify-tier gate checks (wai-vqd8.24, wai-vqd8.5, wai-vqd8.6,
//! wai-vqd8.4, wai-vqd8.22).
//! Responsibilities: the verify gate dispatch used by `evaluate_gates`
//! (skip ledger, second reviewer, canary, E2 falsifier runs, Arbiter
//! severity audit) plus the second-reviewer gate: high-risk classification,
//! reviewer/checkpoint binding, blindness, and the finding-set overlap
//! verdict. The E2
//! falsifier check (wai-vqd8.4) runs each open E2 finding's falsifier by
//! wai itself: fail at HEAD with the claimed reason confirms E2 (and
//! hash-locks its files, wai-vqd8.23); a passing falsifier rejects the
//! finding as not-E2. It never blocks — blocking happens at the fix-review
//! exit (gates_review.rs).
//! Rationale: split out of `gates.rs`/`gates_review.rs` to keep each file
//! within the repo's 1000-line file limit and the 60-line function limit,
//! and to give the verify tier (EGRP G2/G4/G6/G8) its own module.

use std::path::Path;

use super::canary;
use super::gates::{ArtifactInfo, find_step_artifacts};
use super::gates_distinct_tester::run_tied_checkpoints;
use super::gates_skips::skip_ledger_failures;
use crate::commands::pipeline::orchestration::{HighRisk, changed_paths, is_high_risk, overlap};
use crate::commands::pipeline::{PipelineRun, PipelineStep, VerifyGate};
use crate::pipeline_spawn::SpawnCheckpoint;

/// Tier 3 — verify: the skip ledger, the second-reviewer gate, and the
/// canary check, reported cumulatively in gate order.
pub(super) fn verify_gate_failures(
    vg: &VerifyGate,
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Vec<String> {
    let mut failures = Vec::new();
    if vg.skip_ledger {
        failures.extend(skip_ledger_failures(step, project_root));
    }
    if vg.require_second_reviewer {
        failures.extend(second_reviewer_failures(step, run, project_root));
    }
    if vg.canary_check {
        failures.extend(canary::canary_check_failures(step, run, project_root));
    }
    if vg.e2_falsifier {
        failures.extend(e2_falsifier_outcome(run, step, project_root));
    }
    if vg.severity_audit {
        failures.extend(super::severity_audit::audit_outcome(
            run,
            step,
            project_root,
        ));
    }
    failures
}

// ─── E2 falsifiers run by wai (wai-vqd8.4, EGRP G4/G2) ───────────────────────

/// E2 falsifier check at the verify step: for each OPEN E2 finding in the
/// run's latest review, wai itself runs the falsifier encoded in its
/// evidence. Failing at HEAD with the claimed reason CONFIRMS the finding
/// as E2 and hash-locks its falsifier files + the run's skip-marker files
/// (wai-vqd8.23); passing at HEAD REJECTS the finding as not-E2; anything
/// else (no reason match, timeout, malformed evidence) leaves it unconfirmed
/// — demoted to E0. Observational: never blocks.
fn e2_falsifier_outcome(
    run: &PipelineRun,
    step: &PipelineStep,
    project_root: &Path,
) -> Vec<String> {
    let Some(review) = super::gates_review::latest_run_review(step, run, project_root) else {
        println!(
            "    note: e2 falsifier gate (step '{}'): no review of the run yet — nothing \
             to verify",
            step.id
        );
        return Vec::new();
    };
    let parsed = match super::findings::parse_findings(&review.body) {
        Ok(f) => f,
        Err(e) => {
            println!(
                "    note: review '{}' has a malformed egrp-findings block ({e}) — ignored.",
                review.filename
            );
            return Vec::new();
        }
    };
    for f in parsed.iter().filter(|f| {
        f.status == super::findings::FindingStatus::Open
            && f.evidence_level == super::findings::EvidenceLevel::E2
    }) {
        e2_verify_finding(f, run, step, project_root);
    }
    Vec::new()
}

/// Run one open E2 finding's falsifier at the verify step and record the
/// result wai observed (never the agent's claim): confirm + lock, or demote.
fn e2_verify_finding(
    f: &super::findings::Finding,
    run: &PipelineRun,
    step: &PipelineStep,
    project_root: &Path,
) {
    let falsifier = match super::findings::parse_falsifier(&f.evidence) {
        Ok(fx) => fx,
        Err(e) => {
            println!(
                "    note: finding '{}' E2 evidence malformed ({e}) — treated E0, never blocks",
                f.id
            );
            return;
        }
    };
    let outcome = super::findings::run_falsifier(&falsifier, project_root);
    if outcome.fails_with(&falsifier.expect_fail_for) {
        if super::verify::evidence_locks(project_root, &run.run_id, &f.id).is_empty() {
            super::findings::record_evidence_locks(f, run, step, project_root);
        }
        println!(
            "    note: finding '{}' E2 CONFIRMED — falsifier failed at HEAD with the \
             claimed reason (recorded by wai, not the agent)",
            f.id
        );
    } else {
        println!(
            "    note: finding '{}' E2 REJECTED ({}) — demoted to E0, never blocks",
            f.id,
            outcome.reject_reason(&falsifier)
        );
    }
}

// ─── second reviewer (wai-vqd8.5, EGRP G6) ───────────────────────────────────

/// One review-lane checkpoint and the review artifact it produced
/// (`produced_by:` binding, same rule as wai-vqd8.13).
struct BoundReviewer<'a> {
    name: &'a str,
    cp: &'a SpawnCheckpoint,
    artifact: Option<&'a ArtifactInfo>,
}

/// Second-reviewer gate (wai-vqd8.5/.14): classify the run's diff as
/// high-risk (path globs + artifact labels); high-risk demands TWO distinct
/// run+step-tied `--lane review` checkpoints with bound review artifacts,
/// the second blind to the first review's artifact path, and a finding-set
/// overlap verdict (E3 pass / INSUFFICIENT failure); otherwise one reviewer
/// suffices.
pub(super) fn second_reviewer_failures(
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Vec<String> {
    let high = classify_high_risk(step, run, project_root);
    let tied = run_tied_checkpoints(project_root, &run.run_id);
    let reviews = find_step_artifacts(project_root, &run.run_id, &step.id);
    let reviewers: Vec<BoundReviewer<'_>> = tied
        .iter()
        .filter(|(_, cp)| {
            cp.tie.lane.as_deref() == Some("review")
                && cp.tie.step_id.as_deref() == Some(step.id.as_str())
        })
        .map(|(name, cp)| BoundReviewer {
            name,
            cp,
            artifact: reviews
                .iter()
                .find(|a| a.produced_by.as_deref() == Some(cp.session.as_str())),
        })
        .collect();
    if !high.is_high {
        return single_reviewer_outcome(&reviewers, step);
    }
    let mut failures = Vec::new();
    let bound: Vec<&BoundReviewer> = reviewers.iter().filter(|r| r.artifact.is_some()).collect();
    if bound.len() < 2 {
        failures.push(two_reviewers_failure(step, &high, bound.len()));
    }
    failures.extend(blindness_failures(&reviewers));
    if let [a, b, ..] = bound.as_slice() {
        failures.extend(overlap_verdict(a, b));
    }
    failures
}

/// High-risk classification for the gate: labels from this step's artifact
/// tags (run/step/ticket/coverage-manifest bookkeeping tags excluded) plus
/// the run's changed paths (git unavailable → degraded to empty paths).
fn classify_high_risk(step: &PipelineStep, run: &PipelineRun, project_root: &Path) -> HighRisk {
    let labels = artifact_labels(step, run, project_root);
    let paths = changed_paths(project_root).unwrap_or_default();
    is_high_risk(project_root, &paths, &labels)
}

/// Labels for risk classification: every artifact tag that is not
/// pipeline bookkeeping.
fn artifact_labels(step: &PipelineStep, run: &PipelineRun, project_root: &Path) -> Vec<String> {
    find_step_artifacts(project_root, &run.run_id, &step.id)
        .iter()
        .flat_map(|a| a.tags.iter())
        .filter(|t| {
            !t.starts_with("pipeline-run:")
                && !t.starts_with("pipeline-step:")
                && !t.starts_with("ticket:")
                && !t.starts_with("coverage-manifest:")
        })
        .cloned()
        .collect()
}

/// Failure when the high-risk diff lacks two bound reviewers.
fn two_reviewers_failure(step: &PipelineStep, high: &HighRisk, found: usize) -> String {
    format!(
        "step '{}': high-risk change (triggers: {}) requires TWO independent \
         --lane review spawns with review artifacts bound via produced_by \
         (wai-vqd8.5); found {found} — spawn a second blind reviewer via \
         `wai pipeline spawn <name> \"<red-team brief>\" --lane review`",
        step.id,
        high.triggered.join(", ")
    )
}

/// Not high-risk: one reviewer suffices; no review-lane spawn at all is
/// still a failure (the .13 binding rule cannot even be evaluated).
fn single_reviewer_outcome(reviewers: &[BoundReviewer<'_>], step: &PipelineStep) -> Vec<String> {
    if reviewers.is_empty() {
        return vec![format!(
            "step '{}': no review-lane spawn for this step — spawn it via \
             `wai pipeline spawn <name> \"<review brief>\" --lane review` before advancing",
            step.id
        )];
    }
    println!("    second-reviewer gate: change is not high-risk — one reviewer suffices");
    Vec::new()
}

/// Blindness (wai-vqd8.5): no reviewer's brief may name another reviewer's
/// review artifact (`reviews/<filename>`) — the second reviewer must form
/// its findings without seeing the first review.
fn blindness_failures(reviewers: &[BoundReviewer<'_>]) -> Vec<String> {
    let mut failures = Vec::new();
    for (first, artifact) in reviewers.iter().filter_map(|r| r.artifact.map(|a| (r, a))) {
        for second in reviewers {
            if second.name == first.name {
                continue;
            }
            let leak = format!("reviews/{}", artifact.filename);
            if second.cp.prompt.contains(&leak) {
                failures.push(format!(
                    "spawn '{}' brief names the first review artifact '{leak}' — the \
                     second reviewer must be blind to the first review (wai-vqd8.5)",
                    second.name
                ));
            }
        }
    }
    failures
}

/// Overlap verdict over the first two bound reviews (wai-vqd8.14):
/// count-only reviews skip with a note; zero intersection is an
/// INSUFFICIENT failure demanding one more reviewer; agreement passes with
/// the E3 (weak/same-model) annotation.
fn overlap_verdict(a: &BoundReviewer<'_>, b: &BoundReviewer<'_>) -> Vec<String> {
    let (ra, rb) = (
        a.artifact.expect("bound reviewer"),
        b.artifact.expect("bound reviewer"),
    );
    match (
        super::findings::parse_findings(&ra.body),
        super::findings::parse_findings(&rb.body),
    ) {
        (Ok(fa), Ok(fb)) if fa.is_empty() && fb.is_empty() => {
            println!(
                "    note: both reviews are count-only (no egrp-findings block) — \
                 overlap comparison skipped"
            );
            Vec::new()
        }
        (Ok(fa), Ok(fb)) => overlap_failures(
            &fa,
            &fb,
            a.cp.tie.model.as_deref(),
            b.cp.tie.model.as_deref(),
        ),
        (Err(e), _) | (_, Err(e)) => {
            println!("    note: malformed egrp-findings ({e}) — overlap skipped");
            Vec::new()
        }
    }
}

/// E3 / INSUFFICIENT decision for one review pair, with the model-stamped
/// pass message (weak = same model; correlated = lower-bound estimate).
fn overlap_failures(
    fa: &[super::findings::Finding],
    fb: &[super::findings::Finding],
    model_a: Option<&str>,
    model_b: Option<&str>,
) -> Vec<String> {
    let result = overlap(fa, fb, model_a, model_b);
    if result.insufficient {
        return vec![format!(
            "second-reviewer overlap INSUFFICIENT: {} and {} findings share no match — \
             spawn one more --lane review reviewer (EGRP G6/Q6: zero overlap means the \
             missed-defect estimate is undefined, never a pass)",
            fa.len(),
            fb.len()
        )];
    }
    let weak_tag = if result.weak {
        " (weak, same model)"
    } else {
        ""
    };
    println!(
        "    second-reviewer gate pass: E3 agreement{weak_tag} — {} shared finding(s) \
         of {}/{}; unique to first: {}, unique to second: {}; Lincoln–Petersen N≈{:.0}{}",
        result.common.len(),
        fa.len(),
        fb.len(),
        result.only_a.len(),
        result.only_b.len(),
        result.capture_recapture.unwrap_or(0.0),
        if result.correlated {
            " (correlated lower bound)"
        } else {
            ""
        }
    );
    Vec::new()
}
