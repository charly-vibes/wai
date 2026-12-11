//! Unit tests for the review-tier procedural gates (wai-vqd8.26):
//! step review and resolved review.

use crate::commands::pipeline::model::ProceduralGate;

use super::tests_gates::{
    checkpoint, review_failures, review_run, review_step, run_step_tags, tied, write_artifact,
    write_checkpoint, write_review, write_review_body,
};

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

// ── structured findings at the fix-review exit (wai-vqd8.3) ─────────

#[test]
fn resolved_review_evaluates_run_wide_findings_block() {
    // No fix-review re-review: the latest review of the RUN is the ro5u
    // review; its verified E1 finding on an open high blocks the exit.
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
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(
        dir.path().join("src/lib.rs"),
        "a\nlet value = compute();\nc\n",
    )
    .unwrap();
    let body = "```egrp-findings\n{\"findings\":[{\"id\":\"F2\",\"severity\":\"high\",\n\
                \"location\":{\"path\":\"src/lib.rs\",\"line\":2},\"kind\":\"presence\",\n\
                \"evidence_level\":\"E1\",\"evidence\":\"let value = compute();\",\n\
                \"status\":\"open\"}]}\n```";
    write_review_body(
        &dir,
        "ro5u.md",
        &format!(
            "{}\nseverity: {{critical: 0, high: 1}}",
            run_step_tags("ro5u-review")
        ),
        body,
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("F2") && f.contains("high")),
        "got: {failures:?}"
    );
}

// ── batch issue-review claim gate (wai-vqd8.7) ──────────────────────

/// Helper: the claim step gated on a passing batch review.
fn claim_step() -> crate::commands::pipeline::PipelineStep {
    review_step(
        "claim",
        ProceduralGate {
            require_batch_review: true,
            ..Default::default()
        },
    )
}

#[test]
fn claim_refused_without_claim_artifact() {
    let step = claim_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_review(&dir, "orient.md", &run_step_tags("claim"));
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("requires the claimed ticket")),
        "got: {failures:?}"
    );
}

#[test]
fn claim_refused_when_not_covered_by_any_batch_review() {
    let step = claim_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_artifact(
        &dir,
        "research",
        "orient.md",
        "---\ntags: [pipeline-run:test-run, pipeline-step:claim, ticket:wai-abc]\n---\n\nclaim\n",
    );
    write_review(
        &dir,
        "batch.md",
        "tags: [issue-review]\ntickets: [wai-other]\nverdict: pass",
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("wai-abc") && f.contains("not covered")),
        "got: {failures:?}"
    );
}

#[test]
fn claim_passes_when_latest_listing_review_passed() {
    let step = claim_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_artifact(
        &dir,
        "research",
        "orient.md",
        "---\ntags: [pipeline-run:test-run, pipeline-step:claim, ticket:wai-abc]\n---\n\nclaim\n",
    );
    write_review(
        &dir,
        "batch.md",
        "tags: [issue-review]\ntickets: [wai-abc]\nverdict: pass",
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(failures.is_empty(), "got: {failures:?}");
}

#[test]
fn claim_passes_when_batch_lists_prefixed_ticket() {
    // Batch reviews may list ids bare or in `ticket:<id>` form; both match.
    let step = claim_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_artifact(
        &dir,
        "research",
        "orient.md",
        "---\ntags: [pipeline-run:test-run, pipeline-step:claim, ticket:wai-abc]\n---\n\nclaim\n",
    );
    write_review(
        &dir,
        "batch.md",
        "tags: [issue-review]\ntickets: [ticket:wai-abc]\nverdict: pass",
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(failures.is_empty(), "got: {failures:?}");
}

#[test]
fn claim_refused_when_only_listing_review_failed() {
    let step = claim_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_artifact(
        &dir,
        "research",
        "orient.md",
        "---\ntags: [pipeline-run:test-run, pipeline-step:claim, ticket:wai-abc]\n---\n\nclaim\n",
    );
    // Older passing review listing the ticket, then the LATEST listing fails.
    write_review(
        &dir,
        "old.md",
        "tags: [issue-review]\ntickets: [wai-abc]\nverdict: pass",
    );
    std::thread::sleep(std::time::Duration::from_millis(10));
    write_review(
        &dir,
        "new.md",
        "tags: [issue-review]\ntickets: [wai-abc]\nverdict: fail",
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("wai-abc") && f.contains("'fail'") && f.contains("new.md")),
        "got: {failures:?}"
    );
}

// ── spawned review-lane gate (wai-vqd8.13) ──────────────────────────

/// Helper: a step gated on the spawned review lane.
fn review_lane_step() -> crate::commands::pipeline::PipelineStep {
    review_step(
        "ro5u-review",
        ProceduralGate {
            require_spawned_lane: Some("review".to_string()),
            ..Default::default()
        },
    )
}

#[test]
fn review_lane_gate_fails_without_review_spawn() {
    let step = review_lane_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures.iter().any(|f| f.contains("no review-lane spawn")),
        "got: {failures:?}"
    );
}

#[test]
fn review_lane_gate_fails_on_produced_by_mismatch() {
    let step = review_lane_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    write_checkpoint(
        dir.path(),
        "rev-lane",
        &tied(
            checkpoint("subagent:t:review", "review brief", Some("review")),
            "test-run",
            "ro5u-review",
        ),
    );
    write_review(
        &dir,
        "rev.md",
        &format!(
            "{}\nproduced_by: someone-else",
            run_step_tags("ro5u-review")
        ),
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("rev.md") && f.contains("produced_by")),
        "got: {failures:?}"
    );
}

#[test]
fn review_lane_gate_passes_with_spawn_bound_review() {
    let step = review_lane_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    let mut cp = checkpoint("subagent:t:review", "review brief", Some("review"));
    cp.tie.model = Some("openrouter/deepseek/deepseek-v4-flash".to_string());
    write_checkpoint(dir.path(), "rev-lane", &tied(cp, "test-run", "ro5u-review"));
    write_review(
        &dir,
        "rev.md",
        &format!(
            "{}\nproduced_by: subagent:t:review",
            run_step_tags("ro5u-review")
        ),
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(failures.is_empty(), "got: {failures:?}");
}

#[test]
fn review_lane_gate_fails_on_unstamped_review_spawn() {
    let step = review_lane_step();
    let run = review_run();
    let dir = tempfile::tempdir().unwrap();
    let mut cp = checkpoint("subagent:t:review", "review brief", Some("review"));
    cp.tie.run_id = Some("test-run".to_string());
    write_checkpoint(dir.path(), "rev-lane", &cp);
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures.iter().any(|f| f.contains("step stamp")),
        "got: {failures:?}"
    );
}
