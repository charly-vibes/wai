//! Unit tests for the review-tier procedural gates (wai-vqd8.26):
//! step review and resolved review.

use crate::commands::pipeline::model::ProceduralGate;

use super::tests_gates::{review_failures, review_run, review_step, run_step_tags, write_review};

#[test]
fn step_review_gate_fails_without_review_on_step() {
    let step = review_step(
        "ro5u-review",
        ProceduralGate {
            require_step_review: true,
            ..Default::default()
        },
    );
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    let failures = review_failures(&step, &run, &dir);
    assert!(
        !failures.is_empty() && failures.iter().any(|f| f.contains("ro5u-review")),
        "failure must name the step, got: {failures:?}"
    );
}

#[test]
fn step_review_gate_fails_when_severity_missing() {
    let step = review_step(
        "ro5u-review",
        ProceduralGate {
            require_step_review: true,
            ..Default::default()
        },
    );
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_review(&dir, "review.md", &run_step_tags("ro5u-review"));
    let failures = review_failures(&step, &run, &dir);
    assert!(
        !failures.is_empty()
            && failures
                .iter()
                .any(|f| f.contains("severity") && f.contains("review.md")),
        "failure must name the artifact, got: {failures:?}"
    );
}

#[test]
fn step_review_gate_does_not_block_on_finding_counts() {
    let step = review_step(
        "ro5u-review",
        ProceduralGate {
            require_step_review: true,
            ..Default::default()
        },
    );
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_review(
        &dir,
        "review.md",
        &format!(
            "{}\nseverity: {{critical: 3, high: 2}}",
            run_step_tags("ro5u-review")
        ),
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(failures.is_empty(), "got: {failures:?}");
}

#[test]
fn resolved_review_gate_fails_on_unresolved_criticals() {
    let step = review_step(
        "fix-review",
        ProceduralGate {
            require_resolved_review: true,
            max_critical: Some(0),
            ..Default::default()
        },
    );
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    // The latest review of the run is the ro5u review (no fix-review re-review).
    write_review(
        &dir,
        "ro5u.md",
        &format!(
            "{}\nseverity: {{critical: 3, high: 0}}",
            run_step_tags("ro5u-review")
        ),
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(
        !failures.is_empty()
            && failures
                .iter()
                .any(|f| f.contains("critical") && f.contains("3")),
        "got: {failures:?}"
    );
}

#[test]
fn resolved_review_gate_passes_when_criticals_resolved() {
    let step = review_step(
        "fix-review",
        ProceduralGate {
            require_resolved_review: true,
            max_critical: Some(0),
            ..Default::default()
        },
    );
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_review(
        &dir,
        "ro5u.md",
        &format!(
            "{}\nseverity: {{critical: 3, high: 0}}\ncreated_at: 2026-12-01T00:00:00Z",
            run_step_tags("ro5u-review")
        ),
    );
    // Post-fix re-review on the fix-review step declares criticals resolved.
    write_review(
        &dir,
        "refix.md",
        &format!(
            "{}\nseverity: {{critical: 0, high: 0}}\ncreated_at: 2026-12-02T00:00:00Z",
            run_step_tags("fix-review")
        ),
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(failures.is_empty(), "got: {failures:?}");
}

#[test]
fn resolved_review_gate_fails_without_review_of_run() {
    let step = review_step(
        "fix-review",
        ProceduralGate {
            require_resolved_review: true,
            max_critical: Some(0),
            ..Default::default()
        },
    );
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    let failures = review_failures(&step, &run, &dir);
    assert!(
        !failures.is_empty() && failures.iter().any(|f| f.contains("fix-review")),
        "failure must name the step, got: {failures:?}"
    );
}
