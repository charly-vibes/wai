//! Purpose: unit tests for the Pass-0 claim recheck gate (wai-vqd8.16).
//! Responsibilities: metadata presence (G5), base_commit resolution, file
//! drift since base_commit at claim time, and the recheck's no-review
//! guarantee; shares its fixture helpers with the wai-vqd8.7 claim-gate
//! tests.

use std::path::Path;

use crate::commands::pipeline::PipelineStep;
use crate::commands::pipeline::model::ProceduralGate;

use super::tests_gates::{review_failures, review_run, review_step, write_artifact, write_review};

/// The claim step gated on a passing batch review (wai-vqd8.7).
fn claim_step() -> PipelineStep {
    review_step(
        "claim",
        ProceduralGate {
            require_batch_review: true,
            ..Default::default()
        },
    )
}

/// Claim-gate failures for `dir`'s fixture state.
fn claim_gate_failures(dir: &tempfile::TempDir) -> Vec<String> {
    review_failures(&claim_step(), &review_run(), dir)
}

/// Run a git command in `root`, asserting success; returns trimmed stdout.
fn git_out(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Init a git repo in `dir` and commit `file`; returns the commit hash.
fn commit_file(dir: &tempfile::TempDir, file: &str) -> String {
    let root = dir.path();
    git_out(root, &["init", "-q"]);
    git_out(root, &["config", "user.email", "t@t"]);
    git_out(root, &["config", "user.name", "t"]);
    git_out(root, &["config", "commit.gpgsign", "false"]);
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "content\n").unwrap();
    git_out(root, &["add", "-A"]);
    git_out(root, &["commit", "-qm", "base"]);
    git_out(root, &["rev-parse", "HEAD"])
}

/// Overwrite the beads ledger with the single record `record`.
fn write_ledger(dir: &tempfile::TempDir, record: &str) {
    let beads = dir.path().join(".beads");
    std::fs::create_dir_all(&beads).unwrap();
    std::fs::write(beads.join("issues.jsonl"), format!("{record}\n")).unwrap();
}

/// The metadata object body for `file` at `base`, minus the `omit`ted field.
fn metadata_without(file: &str, base: &str, omit: &str) -> String {
    let mut fields: Vec<String> = Vec::new();
    if omit != "lane" {
        fields.push("\"lane\":\"afk\"".to_string());
    }
    if omit != "estimate_minutes" {
        fields.push("\"estimate_minutes\":60".to_string());
    }
    if omit != "files" {
        fields.push(format!("\"files\":[\"{file}\"]"));
    }
    if omit != "base_commit" {
        fields.push(format!("\"base_commit\":\"{base}\""));
    }
    fields.join(",")
}

/// A beads record for `ticket` carrying `metadata_fields`.
fn ticket_record(ticket: &str, metadata_fields: &str) -> String {
    format!("{{\"id\":\"{ticket}\",\"metadata\":{{{metadata_fields}}}}}")
}

/// The claim artifact tagging `ticket` on this run's claim step.
fn write_claim(dir: &tempfile::TempDir, ticket: &str) {
    write_artifact(
        dir,
        "research",
        "claim.md",
        &format!(
            "---\ntags: [pipeline-run:test-run, pipeline-step:claim, ticket:{ticket}]\n---\n\nclaim\n"
        ),
    );
}

/// A batch issue-review listing `ticket` with `verdict`.
pub(super) fn write_batch(dir: &tempfile::TempDir, ticket: &str, verdict: &str) {
    write_review(
        dir,
        "batch.md",
        &format!("tags: [issue-review]\ntickets: [{ticket}]\nverdict: {verdict}"),
    );
}

/// Everything the claim gate needs except the batch review.
///
/// Fixture: a git repo with `file` committed, a matching metadata ledger,
/// and the claim artifact for `ticket`; returns the base commit hash.
pub(super) fn claim_env_without_batch(dir: &tempfile::TempDir, ticket: &str, file: &str) -> String {
    let base = commit_file(dir, file);
    write_ledger(
        dir,
        &ticket_record(ticket, &metadata_without(file, &base, "")),
    );
    write_claim(dir, ticket);
    base
}

/// Full valid claim environment: [`claim_env_without_batch`] plus a passing
/// batch review covering `ticket`.
pub(super) fn valid_claim_env(dir: &tempfile::TempDir, ticket: &str, file: &str) {
    claim_env_without_batch(dir, ticket, file);
    write_batch(dir, ticket, "pass");
}

/// Claim-gate failures with `src/lib.rs` committed at base and the ticket
/// metadata missing the `omit`ted field (empty string = nothing omitted).
fn recheck_failures(dir: &tempfile::TempDir, omit: &str) -> Vec<String> {
    let base = commit_file(dir, "src/lib.rs");
    write_ledger(
        dir,
        &ticket_record("wai-abc", &metadata_without("src/lib.rs", &base, omit)),
    );
    write_claim(dir, "wai-abc");
    write_batch(dir, "wai-abc", "pass");
    claim_gate_failures(dir)
}

/// Relative paths of every file under `root`, sorted.
fn listed_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    out.sort();
    out
}

#[test]
fn recheck_passes_when_metadata_complete_and_files_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let failures = recheck_failures(&dir, "");
    assert!(failures.is_empty(), "got: {failures:?}");
}

#[test]
fn recheck_blocks_missing_lane_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let failures = recheck_failures(&dir, "lane");
    assert!(
        failures.iter().any(|f| f.contains("'lane'")),
        "got: {failures:?}"
    );
}

#[test]
fn recheck_blocks_missing_estimate_minutes_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let failures = recheck_failures(&dir, "estimate_minutes");
    assert!(
        failures.iter().any(|f| f.contains("'estimate_minutes'")),
        "got: {failures:?}"
    );
}

#[test]
fn recheck_blocks_missing_files_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let failures = recheck_failures(&dir, "files");
    assert!(
        failures.iter().any(|f| f.contains("'files'")),
        "got: {failures:?}"
    );
}

#[test]
fn recheck_blocks_missing_base_commit_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let failures = recheck_failures(&dir, "base_commit");
    assert!(
        failures.iter().any(|f| f.contains("'base_commit'")),
        "got: {failures:?}"
    );
}

#[test]
fn recheck_blocks_when_base_commit_does_not_resolve() {
    let dir = tempfile::tempdir().unwrap();
    commit_file(&dir, "src/lib.rs");
    let base = "0123456789abcdef0123456789abcdef01234567";
    write_ledger(
        &dir,
        &ticket_record("wai-abc", &metadata_without("src/lib.rs", base, "")),
    );
    write_claim(&dir, "wai-abc");
    write_batch(&dir, "wai-abc", "pass");
    let failures = claim_gate_failures(&dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains(base) && f.contains("not found")),
        "got: {failures:?}"
    );
}

#[test]
fn recheck_blocks_naming_file_changed_since_base_commit() {
    let dir = tempfile::tempdir().unwrap();
    let base = commit_file(&dir, "src/lib.rs");
    std::fs::write(dir.path().join("src/lib.rs"), "changed\n").unwrap();
    write_ledger(
        &dir,
        &ticket_record("wai-abc", &metadata_without("src/lib.rs", &base, "")),
    );
    write_claim(&dir, "wai-abc");
    write_batch(&dir, "wai-abc", "pass");
    let failures = claim_gate_failures(&dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("src/lib.rs") && f.contains("changed since")),
        "got: {failures:?}"
    );
}

#[test]
fn recheck_reports_drift_without_running_or_requiring_a_review() {
    let dir = tempfile::tempdir().unwrap();
    let base = commit_file(&dir, "src/lib.rs");
    std::fs::write(dir.path().join("src/lib.rs"), "changed\n").unwrap();
    write_ledger(
        &dir,
        &ticket_record("wai-abc", &metadata_without("src/lib.rs", &base, "")),
    );
    write_claim(&dir, "wai-abc");
    write_batch(&dir, "wai-abc", "pass");
    let before = listed_files(dir.path());
    let failures = claim_gate_failures(&dir);
    assert_eq!(
        failures.len(),
        1,
        "staleness alone must block: {failures:?}"
    );
    assert!(failures[0].contains("src/lib.rs"), "got: {failures:?}");
    assert!(
        !failures[0].contains("review"),
        "the recheck must not demand or run a review: {failures:?}"
    );
    assert_eq!(
        listed_files(dir.path()),
        before,
        "no artifacts may be created"
    );
}

#[test]
fn recheck_blocks_when_ticket_absent_from_ledger() {
    let dir = tempfile::tempdir().unwrap();
    let base = commit_file(&dir, "src/lib.rs");
    write_ledger(
        &dir,
        &ticket_record("wai-other", &metadata_without("src/lib.rs", &base, "")),
    );
    write_claim(&dir, "wai-abc");
    write_batch(&dir, "wai-abc", "pass");
    let failures = claim_gate_failures(&dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("wai-abc") && f.contains("issues.jsonl")),
        "got: {failures:?}"
    );
}
