//! Purpose: unit tests for the E2/E3 evidence gate (wai-vqd8.4) and the
//! hash-protected falsifier locks (wai-vqd8.23).
//! Responsibilities: pin the verify-step falsifier run (fail at HEAD with
//! the claimed reason confirms E2 and hash-locks the falsifier files; a
//! passing falsifier rejects the finding as not-E2; malformed evidence
//! demotes to E0), the fix-review exit (still-failing confirmed falsifier
//! blocks, unchanged falsifier with a fixed product passes, a changed
//! protected file reopens the finding, re-lock after a verified fix), E3
//! agreement blocking at the fix-review exit, and E0-only reviews never
//! blocking.
//! Rationale: the evidence gate must block only what wai itself verified —
//! every blocking/demotion boundary here is driven through the real gate
//! evaluation, never through agent-reported results.

use crate::commands::pipeline::findings::{
    EvidenceLevel, Finding, FindingKind, FindingStatus, Location, Severity, parse_falsifier,
    protected_files,
};
use crate::commands::pipeline::model::{ProceduralGate, VerifyGate};
use crate::commands::pipeline::{artifact_hash, read_artifact_lock};

use super::tests_gates::{
    review_failures, review_run, review_step, run_step_tags, verify_step, write_review_body,
};

/// A falsifier keyed to the `FIXME` defect marker in `src/product.rs`: it
/// fails with the claimed reason while the product is broken and passes
/// once the marker is removed. `tests/falsifier.rs` is the cited falsifier
/// file wai must hash-protect.
const FALSIFIER_EVIDENCE: &str = "command=sh -c 'if grep -q FIXME src/product.rs; \
     then echo defect BROKEN; exit 1; fi' expect_fail_for=BROKEN \
     falsifier_files: tests/falsifier.rs";

/// Tempdir project with the cited location (`src/lib.rs`), the product file
/// the falsifier probes (`src/product.rs`, `FIXME`-broken exactly when
/// `broken`), and the falsifier test file (`tests/falsifier.rs`).
fn falsifier_project(broken: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for sub in ["src", "tests"] {
        std::fs::create_dir_all(dir.path().join(sub)).unwrap();
    }
    std::fs::write(dir.path().join("src/lib.rs"), "fn main() {}\n").unwrap();
    let product = if broken {
        "fn compute() {\n    // FIXME BROKEN\n}\n"
    } else {
        "fn compute() {}\n"
    };
    std::fs::write(dir.path().join("src/product.rs"), product).unwrap();
    std::fs::write(
        dir.path().join("tests/falsifier.rs"),
        "// falsifier sentinel v1\n#[test]\nfn t_fails() { assert!(false, \"BROKEN\"); }\n",
    )
    .unwrap();
    dir
}

/// The product fix: remove the `FIXME` marker the falsifier probes.
fn fix_product(dir: &tempfile::TempDir) {
    std::fs::write(dir.path().join("src/product.rs"), "fn compute() {}\n").unwrap();
}

/// Tamper with the protected falsifier file: different content, same
/// sentinel, so its hash drifts while the falsifier keeps failing.
fn tamper_falsifier(dir: &tempfile::TempDir) {
    std::fs::write(
        dir.path().join("tests/falsifier.rs"),
        "// falsifier sentinel v2 (edited)\n#[test]\nfn t_fails() { assert!(false, \"BROKEN\"); }\n",
    )
    .unwrap();
}

/// An `egrp-findings` block with one open E2 finding at (path, line).
fn e2_block(evidence: &str, path: &str, line: u32) -> String {
    format!(
        "```egrp-findings\n{{\"findings\":[{{\"id\":\"F2\",\"severity\":\"high\",\n\
         \"location\":{{\"path\":\"{path}\",\"line\":{line}}},\"kind\":\"presence\",\n\
         \"evidence_level\":\"E2\",\"evidence\":\"{evidence}\",\n\
         \"status\":\"open\"}}]}}\n```"
    )
}

/// An `egrp-findings` block with one open E0 finding (E3 fixtures).
fn e0_block(id: &str, path: &str, line: u32) -> String {
    format!(
        "```egrp-findings\n{{\"findings\":[{{\"id\":\"{id}\",\"severity\":\"high\",\n\
         \"location\":{{\"path\":\"{path}\",\"line\":{line}}},\"kind\":\"absence\",\n\
         \"evidence_level\":\"E0\",\"evidence\":\"no guard\",\n\
         \"status\":\"open\"}}]}}\n```"
    )
}

/// A run review artifact on `step_tag` carrying `body`.
fn write_run_review(dir: &tempfile::TempDir, filename: &str, step_tag: &str, body: &str) {
    write_review_body(
        dir,
        filename,
        &format!(
            "{}\nseverity: {{critical: 0, high: 1}}",
            run_step_tags(step_tag)
        ),
        body,
    );
}

/// Evidence-lock file names under `<root>/.wai/pipeline-runs/locks/`.
fn lock_names(root: &std::path::Path) -> Vec<String> {
    let dir = root.join(".wai").join("pipeline-runs").join("locks");
    let mut names = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return names;
    };
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            names.push(name.to_string());
        }
    }
    names.sort();
    names
}

/// The verify step gated on wai-run E2 falsifiers.
fn e2_verify_step() -> crate::commands::pipeline::PipelineStep {
    verify_step(
        "verify",
        VerifyGate {
            e2_falsifier: true,
            ..Default::default()
        },
    )
}

/// The fix-review exit gate.
fn fix_review_step() -> crate::commands::pipeline::PipelineStep {
    review_step(
        "fix-review",
        ProceduralGate {
            require_resolved_review: true,
            max_critical: Some(0),
            ..Default::default()
        },
    )
}

/// Run the verify step once so a failing falsifier is confirmed and its
/// files hash-locked (the real pipeline order before fix-review).
fn confirm_e2_at_verify(dir: &tempfile::TempDir, evidence: &str) {
    write_run_review(
        dir,
        "ro5u.md",
        "ro5u-review",
        &e2_block(evidence, "src/lib.rs", 1),
    );
    let step = e2_verify_step();
    let failures = review_failures(&step, &review_run(), dir);
    assert!(
        failures.is_empty(),
        "the verify tier never blocks on E2 checks, got: {failures:?}"
    );
    assert!(
        !lock_names(dir.path()).is_empty(),
        "confirmation must have written evidence locks"
    );
}

/// A falsifier failing at HEAD with the claimed reason confirms E2: the
/// verify tier never blocks, and wai hash-locks the finding's cited
/// location plus the cited falsifier test file.
#[test]
fn e2_falsifier_failing_at_head_confirms_and_locks() {
    let dir = falsifier_project(true);
    confirm_e2_at_verify(&dir, FALSIFIER_EVIDENCE);
    let names = lock_names(dir.path());
    assert!(
        names.iter().any(|n| n.contains(".test-run.F2.lock")),
        "confirmation must record a lock for the finding, got: {names:?}"
    );
    let artifacts: Vec<String> = names
        .iter()
        .map(|n| {
            read_artifact_lock(
                &dir.path()
                    .join(".wai")
                    .join("pipeline-runs")
                    .join("locks")
                    .join(n),
            )
            .unwrap()
            .artifact
        })
        .collect();
    assert!(
        artifacts.contains(&"tests/falsifier.rs".to_string()),
        "the cited falsifier file must be hash-locked, got: {artifacts:?}"
    );
    assert!(
        artifacts.contains(&"src/lib.rs".to_string()),
        "the finding's cited location must be hash-locked, got: {artifacts:?}"
    );
}

/// A falsifier passing at HEAD rejects the finding as not-E2: never blocks
/// and records no locks.
#[test]
fn e2_falsifier_passing_at_head_rejects_finding() {
    let dir = falsifier_project(false);
    write_run_review(
        &dir,
        "ro5u.md",
        "ro5u-review",
        &e2_block(FALSIFIER_EVIDENCE, "src/lib.rs", 1),
    );
    let step = e2_verify_step();
    let failures = review_failures(&step, &review_run(), &dir);
    assert!(
        failures.is_empty(),
        "a rejected not-E2 finding never blocks, got: {failures:?}"
    );
    assert!(
        lock_names(dir.path()).is_empty(),
        "a rejected finding must not be hash-locked"
    );
}

/// A falsifier failing WITHOUT the claimed reason is not confirmed: the
/// finding demotes to E0 and no locks are recorded.
#[test]
fn e2_falsifier_failing_without_claimed_reason_not_confirmed() {
    let evidence = "command=sh -c 'echo unrelated noise; exit 1' \
                    expect_fail_for=BROKEN falsifier_files: tests/falsifier.rs";
    let dir = falsifier_project(true);
    write_run_review(
        &dir,
        "ro5u.md",
        "ro5u-review",
        &e2_block(evidence, "src/lib.rs", 1),
    );
    let step = e2_verify_step();
    let failures = review_failures(&step, &review_run(), &dir);
    assert!(failures.is_empty(), "got: {failures:?}");
    assert!(
        lock_names(dir.path()).is_empty(),
        "a falsifier failing for the wrong reason is not confirmed"
    );
}

/// Malformed falsifier evidence demotes the finding to E0 everywhere and
/// records no locks — it never blocks, at verify or at fix-review.
#[test]
fn e2_malformed_evidence_demotes_never_blocks() {
    let dir = falsifier_project(true);
    write_run_review(
        &dir,
        "ro5u.md",
        "ro5u-review",
        &e2_block("the diff plainly shows the bug", "src/lib.rs", 1),
    );
    let verify = e2_verify_step();
    assert!(
        review_failures(&verify, &review_run(), &dir).is_empty(),
        "malformed falsifier evidence must never block at verify"
    );
    assert!(
        review_failures(&fix_review_step(), &review_run(), &dir).is_empty(),
        "malformed falsifier evidence must never block at fix-review"
    );
    assert!(
        lock_names(dir.path()).is_empty(),
        "malformed evidence records no locks"
    );
}

/// Red gate (wai-vqd8.4): a confirmed E2 falsifier that STILL fails at the
/// fix-review exit blocks, naming the finding.
#[test]
fn gate_blocks_unresolved_high_with_failing_e2_falsifier() {
    let dir = falsifier_project(true);
    confirm_e2_at_verify(&dir, FALSIFIER_EVIDENCE);
    let failures = review_failures(&fix_review_step(), &review_run(), &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("F2") && f.contains("still fails")),
        "still-failing confirmed falsifier must block naming the finding, got: {failures:?}"
    );
}

/// The product was fixed while the falsifier and its locked files stayed
/// untouched: hashes match, the falsifier passes, the gate passes.
#[test]
fn unchanged_falsifier_passes_the_fix_review_gate() {
    let dir = falsifier_project(true);
    confirm_e2_at_verify(&dir, FALSIFIER_EVIDENCE);
    fix_product(&dir);
    let failures = review_failures(&fix_review_step(), &review_run(), &dir);
    assert!(
        failures.is_empty(),
        "unchanged falsifier with verified fix must pass, got: {failures:?}"
    );
}

/// Red gate (wai-vqd8.23): editing a hash-protected falsifier file reopens
/// the finding (status back to open in the gate view) and blocks until the
/// falsifier verifies at E2 again.
#[test]
fn editing_protected_falsifier_reopens_finding() {
    let dir = falsifier_project(true);
    confirm_e2_at_verify(&dir, FALSIFIER_EVIDENCE);
    tamper_falsifier(&dir);
    let failures = review_failures(&fix_review_step(), &review_run(), &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("F2") && f.contains("REOPENS") && f.contains("tests/falsifier.rs")),
        "changed protected falsifier must reopen the finding, got: {failures:?}"
    );
}

/// A drifted protected hash plus a passing falsifier is a verified fix: wai
/// re-locks with the current hashes, the exit passes, and the refreshed
/// lock keeps the subsequent gate run green.
#[test]
fn relock_after_verified_fix_passes_subsequent_gate() {
    let dir = falsifier_project(true);
    confirm_e2_at_verify(&dir, FALSIFIER_EVIDENCE);
    tamper_falsifier(&dir);
    fix_product(&dir);
    let step = fix_review_step();
    let failures = review_failures(&step, &review_run(), &dir);
    assert!(
        failures.is_empty(),
        "verified fix re-locks and passes, got: {failures:?}"
    );
    let falsifier_lock = lock_names(dir.path())
        .iter()
        .map(|n| {
            dir.path()
                .join(".wai")
                .join("pipeline-runs")
                .join("locks")
                .join(n)
        })
        .find(|p| {
            read_artifact_lock(p)
                .map(|l| l.artifact == "tests/falsifier.rs")
                .unwrap_or(false)
        });
    let Some(path) = falsifier_lock else {
        panic!("falsifier lock must survive the re-lock");
    };
    let lock = read_artifact_lock(&path).unwrap();
    assert_eq!(
        lock.lock_hash,
        artifact_hash(&dir.path().join("tests/falsifier.rs")).unwrap(),
        "re-lock must record the tampered-but-verified file's current hash"
    );
    let again = review_failures(&step, &review_run(), &dir);
    assert!(
        again.is_empty(),
        "post-re-lock gate run passes, got: {again:?}"
    );
}

/// E3 agreement (wai-vqd8.4): the same defect reported by a second review
/// makes an open high+ finding block at the fix-review exit even without
/// machine-checked E1.
#[test]
fn e3_agreed_open_high_blocks_at_fix_review() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/edge.rs"), "fn guard() {}\n").unwrap();
    write_run_review(
        &dir,
        "ro5u.md",
        "ro5u-review",
        &e0_block("R1", "src/edge.rs", 1),
    );
    std::thread::sleep(std::time::Duration::from_millis(20));
    write_run_review(
        &dir,
        "second.md",
        "ro5u-review",
        &e0_block("S1", "src/edge.rs", 1),
    );
    let failures = review_failures(&fix_review_step(), &review_run(), &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("S1") && f.contains("E3")),
        "E3-agreed open high finding must block without E1, got: {failures:?}"
    );
}

/// Without agreement (different defects) and without E1, an open high+
/// finding stays a non-blocking note.
#[test]
fn e3_not_agreed_open_high_is_note_only() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/edge.rs"), "fn guard() {}\n").unwrap();
    write_run_review(
        &dir,
        "ro5u.md",
        "ro5u-review",
        &e0_block("R1", "src/other.rs", 9),
    );
    std::thread::sleep(std::time::Duration::from_millis(20));
    write_run_review(
        &dir,
        "second.md",
        "ro5u-review",
        &e0_block("S1", "src/edge.rs", 1),
    );
    let failures = review_failures(&fix_review_step(), &review_run(), &dir);
    assert!(
        failures.is_empty(),
        "no agreement, no E1: open high finding stays a note, got: {failures:?}"
    );
}

/// A review whose only findings are E0 never blocks the fix-review exit.
#[test]
fn e0_only_review_never_blocks_the_fix_review_exit() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/edge.rs"), "fn guard() {}\n").unwrap();
    write_run_review(
        &dir,
        "ro5u.md",
        "ro5u-review",
        &e0_block("R1", "src/edge.rs", 1),
    );
    let failures = review_failures(&fix_review_step(), &review_run(), &dir);
    assert!(
        failures.is_empty(),
        "E0-only review never blocks, got: {failures:?}"
    );
}

/// Helper: an E2 finding with the given evidence.
fn finding_with_evidence(evidence: &str) -> Finding {
    Finding {
        id: "F1".to_string(),
        severity: Severity::High,
        location: Location {
            path: "src/lib.rs".to_string(),
            line: 1,
        },
        kind: FindingKind::Presence,
        evidence_level: EvidenceLevel::E2,
        evidence: evidence.to_string(),
        status: FindingStatus::Open,
        resolution: None,
    }
}

/// The falsifier parser extracts the shell command (ending at the
/// `expect_fail_for=` separator) and the reason substring.
#[test]
fn parse_falsifier_reads_command_reason_and_files() {
    let f = parse_falsifier(FALSIFIER_EVIDENCE).unwrap();
    assert!(
        f.command.starts_with("sh -c 'if grep -q FIXME"),
        "got: {}",
        f.command
    );
    assert!(f.command.ends_with("fi'"), "got: {}", f.command);
    assert_eq!(f.expect_fail_for, "BROKEN");
}

/// Missing `command=`, missing separator, or an empty reason are parse
/// errors the gates report as demotion notes.
#[test]
fn parse_falsifier_rejects_malformed_evidence() {
    assert!(parse_falsifier("no falsifier here").is_err());
    assert!(parse_falsifier("command=true").is_err());
    let err = parse_falsifier("command=true expect_fail_for=").unwrap_err();
    assert!(err.contains("expect_fail_for"), "got: {err}");
}

/// Protected files are the cited location plus existing test paths named in
/// the evidence; missing paths drop out.
#[test]
fn protected_files_hash_location_and_existing_test_paths() {
    let dir = falsifier_project(true);
    let evidence = format!("{FALSIFIER_EVIDENCE} tests/never_written.rs");
    let f = finding_with_evidence(&evidence);
    let mut got = protected_files(&f, dir.path());
    got.sort();
    assert_eq!(
        got,
        vec![
            std::path::PathBuf::from("src/lib.rs"),
            std::path::PathBuf::from("tests/falsifier.rs"),
        ],
        "missing files drop out, cited location stays: {got:?}"
    );
}
