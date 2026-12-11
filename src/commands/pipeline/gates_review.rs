//! Purpose: review-tier procedural gate checks (wai-vqd8.26, wai-vqd8.3,
//! wai-vqd8.4, wai-vqd8.7, wai-vqd8.23).
//! Responsibilities: step-review presence/severity checks, resolved-review
//! severity-maxima checks plus structured-findings evaluation at the
//! fix-review exit — E1-verified and E3-agreed open high+ findings block,
//! confirmed E2 falsifiers are re-run and must now pass (with hash-protected
//! falsifier files, wai-vqd8.23) — the require_review artifact/review
//! pairing check, and the batch issue-review claim gate with its Pass-0
//! recheck (wai-vqd8.16); plus the dispatch wrapper used by
//! `evaluate_gates`. Verify-tier checks (skip ledger, second
//! reviewer, canary, verify-step falsifier runs) live in `gates_verify.rs`.
//! Rationale: split out of `gates.rs` to keep each file within the repo's
//! 1000-line file limit and the 60-line function limit.

use std::path::Path;

use super::gates::{ArtifactInfo, collect_artifacts_from_project, find_step_artifacts};
use crate::commands::pipeline::{PipelineRun, PipelineStep, ProceduralGate};

/// Review-tier procedural failures: dispatches `require_step_review` /
/// `require_resolved_review` (wai-vqd8.26) in gate order; empty when none
/// applies or all pass.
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
    let mut failures = Vec::new();
    if pg.require_resolved_review {
        failures.extend(resolved_review_failures(pg, step, run, project_root));
    }
    failures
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
        if !review.severity.declared {
            failures.push(format!(
                "Review artifact '{}' does not declare a `severity:` frontmatter; it must declare its finding counts explicitly.",
                review.filename
            ));
        }
        failures.extend(check_review_maxima(pg, review));
    }
    failures
}

/// The review the resolved-review gate evaluates: a review tagged with this
/// step if one exists, else the latest review of the run (wai-vqd8.26).
/// Shared with the verify tier's E2 falsifier check (wai-vqd8.4).
pub(super) fn latest_run_review(
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Option<ArtifactInfo> {
    let candidates = find_step_artifacts(project_root, &run.run_id, &step.id)
        .into_iter()
        .filter(|a| a.artifact_type == "review")
        .collect::<Vec<_>>();
    let candidates = if candidates.is_empty() {
        find_run_reviews(project_root, &run.run_id)
    } else {
        candidates
    };
    candidates
        .into_iter()
        .max_by(|a, b| a.created_at.cmp(&b.created_at))
}

/// Tier 2 — procedural (resolved review, wai-vqd8.26): the latest review of
/// the run — a review tagged with this step if one exists, else the latest
/// review of the run — must stay within the configured severity maxima
/// (wai-vqd8.3: its `egrp-findings` block is evaluated too). No review
/// artifact for the run at this point is a failure.
pub(super) fn resolved_review_failures(
    pg: &ProceduralGate,
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Vec<String> {
    let Some(review) = latest_run_review(step, run, project_root) else {
        return vec![format!(
            "Step '{}' requires a review of the run (tag: pipeline-run:{}). None found.",
            step.id, run.run_id
        )];
    };
    let mut failures = check_review_maxima(pg, &review);
    failures.extend(findings_failures(&review, run, step, project_root));
    failures
}

/// wai-vqd8.3/.4/.23: evaluate the latest review's `egrp-findings` block at
/// the fix-review exit. Blocking, in gate order: confirmed E2 falsifiers
/// that still fail (or whose hash-protected files drifted — the finding
/// REOPENS), E1-verified open high+ findings, E3-agreed open high+ findings
/// (independent second-reviewer agreement). Failed checks demote to E0 and
/// unchecked findings are printed as notes — the failure list stays empty
/// for them.
fn findings_failures(
    review: &ArtifactInfo,
    run: &PipelineRun,
    step: &PipelineStep,
    project_root: &Path,
) -> Vec<String> {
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
    if parsed.is_empty() {
        return Vec::new();
    }
    let mut failures = e2_falsifier_failures(&parsed, run, step, project_root);
    let agreed = e3_agreed_ids(review, run, project_root);
    let eval = super::findings::evaluate_findings_with_agreement(
        &parsed,
        &review.filename,
        project_root,
        &agreed,
    );
    for note in &eval.notes {
        println!("    {note}");
    }
    failures.extend(eval.blocking);
    failures
}

/// wai-vqd8.4/.23: re-run each open E2 finding's falsifier at the
/// fix-review exit — it must PASS now. Still failing blocks (as a reopen
/// when a hash-protected file drifted), a passing falsifier re-locks, and
/// demoted/absent falsifiers never block.
fn e2_falsifier_failures(
    findings: &[super::findings::Finding],
    run: &PipelineRun,
    step: &PipelineStep,
    project_root: &Path,
) -> Vec<String> {
    use super::findings::{E2Check, EvidenceLevel, FindingStatus};
    let mut failures = Vec::new();
    let open_e2 = |f: &&super::findings::Finding| {
        f.status == FindingStatus::Open && f.evidence_level == EvidenceLevel::E2
    };
    for f in findings.iter().filter(open_e2) {
        match super::findings::e2_fix_review_check(f, run, step, project_root) {
            E2Check::Demoted(reason) => e2_demote_note(f, &reason),
            E2Check::ConfirmedNow => e2_confirmed_failure(f, &mut failures),
            E2Check::VerifiedFixed => e2_relock_note(f),
            E2Check::StillFailing(drift) => e2_still_failing_failure(f, drift, &mut failures),
        }
    }
    failures
}

/// First-sight confirmation note: the falsifier failed at HEAD for the
/// claimed reason, so the finding is real E2 — and its files are locked.
fn e2_confirmed_failure(f: &super::findings::Finding, failures: &mut Vec<String>) {
    println!(
        "    note: finding '{}' E2 confirmed — falsifier failed at HEAD with the claimed \
         reason; falsifier files hash-locked (wai-vqd8.23)",
        f.id
    );
    if f.severity.is_high_plus() {
        failures.push(format!(
            "review finding '{}' ({} + open) has a CONFIRMED E2 falsifier that still \
             FAILS at HEAD — fix it or resolve the finding (with a re-review) before \
             advancing",
            f.id, f.severity
        ));
    }
}

/// Demotion note: the falsifier could not confirm the finding as E2 —
/// treated E0, never blocking.
fn e2_demote_note(f: &super::findings::Finding, reason: &str) {
    println!(
        "    note: finding '{}' E2 not confirmed ({reason}) — demoted to E0, non-blocking",
        f.id
    );
}

/// Verified-fix note: the falsifier passes after fixes — re-lock happened.
fn e2_relock_note(f: &super::findings::Finding) {
    println!(
        "    note: finding '{}' falsifier passes after fixes — protected falsifier files \
         re-locked (wai-vqd8.23)",
        f.id
    );
}

/// Still-failing failure (blocking for high+): hashes intact means the fix
/// did not land; drifted hashes mean the finding REOPENS.
fn e2_still_failing_failure(
    f: &super::findings::Finding,
    drift: Vec<String>,
    failures: &mut Vec<String>,
) {
    let detail = if drift.is_empty() {
        "the falsifier still fails after fixes".to_string()
    } else {
        format!(
            "protected falsifier file(s) changed since E2 confirmation ({}) — the finding \
             REOPENS",
            drift.join(", ")
        )
    };
    let message = format!(
        "review finding '{}' ({} + open): {detail} — restore the falsifier or re-verify \
         it at E2 before advancing",
        f.id, f.severity
    );
    if f.severity.is_high_plus() {
        failures.push(message);
    } else {
        println!("    {message}");
    }
}

/// wai-vqd8.4: the findings of the evaluated review that an independent
/// second review also reports (E3) — the overlap verdict recomputed over
/// the evaluated review and the latest other review of the run, when two
/// exist. Count-only or malformed partners yield no agreement.
fn e3_agreed_ids(review: &ArtifactInfo, run: &PipelineRun, project_root: &Path) -> Vec<String> {
    use crate::commands::pipeline::orchestration::overlap;
    let other = find_run_reviews(project_root, &run.run_id)
        .into_iter()
        .filter(|a| a.filename != review.filename)
        .max_by(|a, b| a.created_at.cmp(&b.created_at));
    let Some(other) = other else {
        return Vec::new();
    };
    match (
        super::findings::parse_findings(&review.body),
        super::findings::parse_findings(&other.body),
    ) {
        (Ok(fa), Ok(fb)) if !fa.is_empty() && !fb.is_empty() => {
            overlap(&fa, &fb, None, None).common
        }
        (Err(e), _) | (_, Err(e)) => {
            println!("    note: malformed egrp-findings ({e}) — E3 agreement skipped");
            Vec::new()
        }
        _ => Vec::new(),
    }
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
    over(review.severity.critical, pg.max_critical, "critical")
        .into_iter()
        .chain(over(review.severity.high, pg.max_high, "high"))
        .collect()
}

/// Tier 2 — procedural (require_review): every reviewable artifact must have
/// a review whose critical/high finding counts stay within the configured
/// maxima.
pub(super) fn procedural_review_failures(
    pg: &ProceduralGate,
    step_artifacts: &[ArtifactInfo],
) -> Vec<String> {
    let mut failures = Vec::new();
    let reviewable: Vec<_> = step_artifacts
        .iter()
        .filter(|a| {
            if a.artifact_type == "review" {
                return false; // reviews never need reviews
            }
            pg.review_types.is_empty() || pg.review_types.contains(&a.artifact_type)
        })
        .collect();

    let review_artifacts: Vec<_> = step_artifacts
        .iter()
        .filter(|a| a.artifact_type == "review")
        .collect();

    for artifact in &reviewable {
        let review = review_artifacts
            .iter()
            .find(|r| r.reviews_target.as_deref() == Some(&artifact.filename));
        let Some(review) = review else {
            failures.push(format!("Artifact '{}' has no review.", artifact.filename));
            continue;
        };
        if let Some(max_crit) = pg.max_critical
            && review.severity.critical > max_crit
        {
            failures.push(format!(
                "Review of '{}' has {} critical findings (max: {}).",
                artifact.filename, review.severity.critical, max_crit
            ));
        }
        if let Some(max_h) = pg.max_high
            && review.severity.high > max_h
        {
            failures.push(format!(
                "Review of '{}' has {} high findings (max: {}).",
                artifact.filename, review.severity.high, max_h
            ));
        }
    }
    failures
}

/// Tier 2 — procedural (claim gate, wai-vqd8.7 EGRP Q12): the run must
/// record exactly one claimed ticket (a `ticket:<id>` tag on an artifact of
/// the run) and the LATEST `issue-review` batch artifact listing that ticket
/// must have `verdict: pass`.
///
/// Batch issue-review convention: a review artifact tagged `issue-review`
/// whose frontmatter carries `tickets: [id, ...]` (flow sequence listing
/// every ticket the batch covered) and `verdict: pass` (or otherwise).
/// Cross-ticket defects — shared files, deps, stale base_commit — only
/// surface in a batch; a per-ticket review cannot substitute for it, so no
/// batch listing the ticket means the claim is refused.
///
/// wai-vqd8.16: the claim gate also re-runs Pass-0 checks on the claimed
/// ticket — required metadata (lane, estimate_minutes, files, base_commit;
/// G5: missing blocks), base_commit resolution, and file drift since
/// base_commit — reported cumulatively; the recheck runs no review.
pub(super) fn batch_review_failures(
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Vec<String> {
    let claimed = claimed_tickets(step, run, project_root);
    let [claim] = claimed.as_slice() else {
        return vec![if claimed.is_empty() {
            format!(
                "Step '{}' requires the claimed ticket recorded as a `ticket:<id>` tag on an \
                 artifact of this run — record the claim with \
                 `wai add research \"CLAIM: <id>\" --tags \"ticket:<id>\"`.",
                step.id
            )
        } else {
            format!(
                "Step '{}' records multiple ticket claims ({}) — a run claims exactly one \
                 ticket; fix the claim tags before advancing.",
                step.id,
                claimed.join(", ")
            )
        }];
    };
    let reviews = find_issue_reviews(project_root);
    let recheck = super::gates::claim_recheck_failures(claim, project_root);
    let Some(latest) = reviews
        .iter()
        // Batch entries may be bare ids or prefixed `ticket:<id>` forms;
        // compare both against the bare claimed id.
        .filter(|r| {
            r.batch
                .tickets
                .iter()
                .any(|t| t.strip_prefix("ticket:").unwrap_or(t) == claim.as_str())
        })
        .max_by(|a, b| a.created_at.cmp(&b.created_at))
    else {
        let mut failures = vec![format!(
            "Ticket '{claim}' is not covered by any issue-review batch artifact — run the \
             batch issue-review (review artifact tagged `issue-review`, frontmatter \
             `tickets: [{claim}]`, `verdict: pass`) before claiming."
        )];
        failures.extend(recheck);
        return failures;
    };
    if latest.batch.verdict.as_deref() == Some("pass") {
        return recheck;
    }
    let mut failures = vec![format!(
        "Ticket '{claim}' is covered by issue-review artifact '{}' with verdict '{}' (the \
         latest review listing it) — the claim is refused until a passing batch review \
         covers it.",
        latest.filename,
        latest.batch.verdict.as_deref().unwrap_or("(none)")
    )];
    failures.extend(recheck);
    failures
}

/// Distinct ticket ids claimed by this run: `ticket:<id>` tags on this
/// step's artifacts, else on any artifact of the run — normalised to bare
/// ids (the form batch reviews list), sorted, deduplicated.
fn claimed_tickets(step: &PipelineStep, run: &PipelineRun, project_root: &Path) -> Vec<String> {
    let claim_tag = |a: &ArtifactInfo| {
        a.tags
            .iter()
            .filter_map(|t| t.strip_prefix("ticket:").map(str::to_string))
            .collect::<Vec<_>>()
    };
    let mut tags: Vec<String> = find_step_artifacts(project_root, &run.run_id, &step.id)
        .iter()
        .flat_map(claim_tag)
        .collect();
    if tags.is_empty() {
        tags = find_run_artifacts(project_root, &run.run_id)
            .iter()
            .flat_map(claim_tag)
            .collect();
    }
    tags.sort();
    tags.dedup();
    tags
}

/// Find all artifacts in any project tagged with the given run ID,
/// regardless of step.
fn find_run_artifacts(project_root: &Path, run_id: &str) -> Vec<ArtifactInfo> {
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
    artifacts
}

/// Find all review artifacts in any project tagged with the given run ID,
/// regardless of step.
fn find_run_reviews(project_root: &Path, run_id: &str) -> Vec<ArtifactInfo> {
    let mut artifacts = find_run_artifacts(project_root, run_id);
    artifacts.retain(|a| a.artifact_type == "review");
    artifacts
}

/// All review artifacts in any project tagged `issue-review`. Batch reviews
/// audit the backlog rather than one run, so they are not run-scoped and
/// every claim gate sees all of them.
fn find_issue_reviews(project_root: &Path) -> Vec<ArtifactInfo> {
    let projects = crate::config::projects_dir(project_root);
    let mut artifacts = Vec::new();
    let Ok(entries) = std::fs::read_dir(&projects) else {
        return artifacts;
    };
    for entry in entries.flatten() {
        let project_dir = entry.path();
        if project_dir.is_dir() {
            collect_artifacts_from_project(&project_dir, "issue-review", None, &mut artifacts);
        }
    }
    artifacts.retain(|a| a.artifact_type == "review");
    artifacts
}
