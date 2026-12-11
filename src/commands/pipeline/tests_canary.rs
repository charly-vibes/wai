//! Unit tests for review canaries (wai-vqd8.6, EGRP G8): injection bound
//! checks, copy-only application (working tree untouched), record writing,
//! and the verify-step canary gate (hit / META miss / no-record pass).

use super::canary::{
    CanaryRecord, DEFAULT_CANARIES, canary_check_failures, pick_canary, prepare_in_project,
    should_inject,
};
use super::tests_gates::{
    checkpoint, review_failures, review_run, run_step_tags, tied, verify_step, write_checkpoint,
    write_review_body,
};
use crate::commands::pipeline::{PipelineStep, VerifyGate};
use std::path::Path;

fn canary_model_step() -> PipelineStep {
    PipelineStep {
        id: "verify".to_string(),
        prompt: "test".to_string(),
        gate: None,
        lock: false,
    }
}

fn write_record(root: &Path, spawn: &str, canary_id: &str, hint: &str) {
    let dir = root.join(".wai/pipeline-runs/canaries");
    std::fs::create_dir_all(&dir).unwrap();
    let record = CanaryRecord {
        canary_id: canary_id.to_string(),
        kind: "off-by-one".to_string(),
        injected_at: "2026-12-11T00:00:00Z".to_string(),
        expected_location: hint.to_string(),
        run_id: Some("test-run".to_string()),
        spawn: Some(spawn.to_string()),
    };
    std::fs::write(
        dir.join(format!("{spawn}.json")),
        serde_json::to_string(&record).unwrap(),
    )
    .unwrap();
}

fn findings_block(path: &str, line: u32) -> String {
    format!(
        "```egrp-findings\n{{\"findings\":[{{\"id\":\"F1\",\"severity\":\"medium\",\n\
         \"location\":{{\"path\":\"{path}\",\"line\":{line}}},\"kind\":\"presence\",\n\
         \"evidence_level\":\"E0\",\"evidence\":\"quote\",\"status\":\"open\"}}]}}\n```"
    )
}

fn review_with_finding(dir: &tempfile::TempDir, filename: &str, path: &str, line: u32) {
    write_review_body(
        dir,
        filename,
        &format!(
            "{}\nseverity: {{critical: 0, high: 1}}\nproduced_by: rev1",
            run_step_tags("verify")
        ),
        &findings_block(path, line),
    );
}

// ── injection roll ───────────────────────────────────────────────────

#[test]
fn should_inject_is_never_at_p_zero_and_always_at_p_one() {
    assert!(!should_inject(0.0));
    assert!(should_inject(1.0));
}

#[test]
fn default_canaries_cover_three_languages() {
    assert_eq!(DEFAULT_CANARIES.len(), 3);
    let mut langs: Vec<_> = DEFAULT_CANARIES.iter().map(|c| c.language).collect();
    langs.sort();
    assert_eq!(langs, vec!["python", "rust", "typescript"]);
    for c in &DEFAULT_CANARIES {
        assert!(!c.fixture.is_empty() && !c.location_hint.is_empty() && !c.id.is_empty());
    }
    let picked = pick_canary();
    assert!(DEFAULT_CANARIES.iter().any(|c| c.id == picked.id));
}

// ── injection applies to the COPY only ───────────────────────────────

#[test]
fn injected_canary_present_only_in_copy() {
    let dir = tempfile::tempdir().unwrap();
    let diff = dir.path().join("input.diff");
    std::fs::write(&diff, "diff --git a/x b/x\n--- a/x\n+++ b/x\n").unwrap();
    let original = std::fs::read_to_string(&diff).unwrap();

    let record = prepare_in_project(dir.path(), &diff, true, Some("rev1"))
        .unwrap()
        .expect("injection must produce a record");

    // The working-tree source file is untouched.
    assert_eq!(std::fs::read_to_string(&diff).unwrap(), original);
    // The copy carries the seeded defect.
    let copy = std::path::PathBuf::from(format!("{}.canary-copy", diff.display()));
    let copy_text = std::fs::read_to_string(&copy).unwrap();
    assert!(copy_text.starts_with(&original));
    // The record ties canary + run + spawn.
    let canary = DEFAULT_CANARIES
        .iter()
        .find(|c| c.id == record.canary_id)
        .expect("record must reference a known canary");
    assert!(copy_text.contains(canary.fixture));
    assert_eq!(record.expected_location, canary.location_hint);
    assert_eq!(record.spawn.as_deref(), Some("rev1"));
    // Outside a run the record carries no run stamp (the verify gate only
    // scopes run-stamped records).
    let stored =
        std::fs::read_to_string(dir.path().join(".wai/pipeline-runs/canaries/rev1.json")).unwrap();
    assert!(stored.contains(&record.canary_id));
    assert!(stored.contains(canary.location_hint));
}

#[test]
fn no_injection_leaves_no_copy_and_no_record() {
    let dir = tempfile::tempdir().unwrap();
    let diff = dir.path().join("input.diff");
    std::fs::write(&diff, "original diff\n").unwrap();
    let record = prepare_in_project(dir.path(), &diff, false, Some("rev1")).unwrap();
    assert!(record.is_none());
    assert!(!Path::new(&format!("{}.canary-copy", diff.display())).exists());
    assert!(
        !dir.path()
            .join(".wai/pipeline-runs/canaries/rev1.json")
            .exists()
    );
}

// ── verify-step canary gate ──────────────────────────────────────────

#[test]
fn canary_hit_detected_when_review_finding_matches_hint() {
    let dir = tempfile::tempdir().unwrap();
    let canary = &DEFAULT_CANARIES[0];
    write_record(dir.path(), "rev1", canary.id, canary.location_hint);
    review_with_finding(&dir, "rev.md", "src/loop.rs", 11);
    let failures = canary_check_failures(&canary_model_step(), &review_run(), dir.path());
    assert!(failures.is_empty(), "hit must pass, got: {failures:?}");
}

#[test]
fn canary_miss_produces_meta_failure_naming_model() {
    let dir = tempfile::tempdir().unwrap();
    let canary = &DEFAULT_CANARIES[0];
    write_record(dir.path(), "rev1", canary.id, canary.location_hint);
    review_with_finding(&dir, "rev.md", "src/other.rs", 3);
    let failures = canary_check_failures(&canary_model_step(), &review_run(), dir.path());
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains("META: canary"), "got: {}", failures[0]);
    assert!(failures[0].contains(canary.id) && failures[0].contains("default"));
}

#[test]
fn canary_miss_names_checkpoint_model() {
    let dir = tempfile::tempdir().unwrap();
    let canary = &DEFAULT_CANARIES[0];
    write_record(dir.path(), "rev1", canary.id, canary.location_hint);
    review_with_finding(&dir, "rev.md", "src/other.rs", 3);
    let mut cp = checkpoint("rev1", "review brief", Some("review"));
    cp.tie.run_id = Some("test-run".to_string());
    cp.tie.step_id = Some("verify".to_string());
    cp.tie.model = Some("glm-x".to_string());
    write_checkpoint(dir.path(), "rev1", &tied(cp, "test-run", "verify"));
    let failures = canary_check_failures(&canary_model_step(), &review_run(), dir.path());
    assert!(failures[0].contains("glm-x"), "got: {}", failures[0]);
}

#[test]
fn no_canary_record_passes_gate() {
    let dir = tempfile::tempdir().unwrap();
    let failures = canary_check_failures(&canary_model_step(), &review_run(), dir.path());
    assert!(failures.is_empty(), "no injection happened → pass");
}

#[test]
fn canary_records_of_other_runs_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let canary = &DEFAULT_CANARIES[0];
    let other = dir.path().join(".wai/pipeline-runs/canaries");
    std::fs::create_dir_all(&other).unwrap();
    let record = CanaryRecord {
        canary_id: canary.id.to_string(),
        kind: canary.kind.to_string(),
        injected_at: "2026-12-11T00:00:00Z".to_string(),
        expected_location: canary.location_hint.to_string(),
        run_id: Some("another-run".to_string()),
        spawn: None,
    };
    std::fs::write(
        other.join("rev.json"),
        serde_json::to_string(&record).unwrap(),
    )
    .unwrap();
    let failures = canary_check_failures(&canary_model_step(), &review_run(), dir.path());
    assert!(
        failures.is_empty(),
        "records from other runs must not fail this run"
    );
}

#[test]
fn canary_gate_wired_through_procedural_tier() {
    let dir = tempfile::tempdir().unwrap();
    let step = verify_step(
        "verify",
        VerifyGate {
            canary_check: true,
            ..Default::default()
        },
    );
    let run = review_run();
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures.is_empty(),
        "no record → gate passes, got: {failures:?}"
    );

    write_record(
        dir.path(),
        "rev1",
        DEFAULT_CANARIES[0].id,
        DEFAULT_CANARIES[0].location_hint,
    );
    let failures = review_failures(&step, &run, &dir);
    assert!(
        failures.iter().any(|f| f.contains("META: canary")),
        "miss must surface as gate failure, got: {failures:?}"
    );
}

#[test]
fn canary_line_tolerance_matches_nearby_lines() {
    let dir = tempfile::tempdir().unwrap();
    let canary = &DEFAULT_CANARIES[0]; // hint line 11
    write_record(dir.path(), "rev1", canary.id, canary.location_hint);
    // Appended hunks shift lines; ±10 still counts as a hit.
    review_with_finding(&dir, "rev.md", "src/loop.rs", 19);
    let failures = canary_check_failures(&canary_model_step(), &review_run(), dir.path());
    assert!(
        failures.is_empty(),
        "nearby line is a hit, got: {failures:?}"
    );

    // A far-away finding (line 40, outside ±10) is a miss — in a fresh
    // workspace so the nearby review above cannot satisfy the check.
    let far = tempfile::tempdir().unwrap();
    write_record(far.path(), "rev1", canary.id, canary.location_hint);
    review_with_finding(&far, "rev.md", "src/loop.rs", 40);
    let failures = canary_check_failures(&canary_model_step(), &review_run(), far.path());
    assert_eq!(failures.len(), 1, "a far-away finding is not a hit");
}
