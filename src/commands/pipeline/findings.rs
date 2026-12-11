//! Purpose: structured review findings + mechanically checked evidence
//! (wai-vqd8.3, wai-vqd8.4, wai-vqd8.23, EGRP G2/G4/G9).
//! Responsibilities: model the incitaciones finding record (id, severity,
//! location, kind, evidence_level, evidence, status, resolution), parse and
//! serialize it as a fenced `egrp-findings` JSON block carried in a review
//! artifact body, verify E1 quotes against the working tree with
//! whitespace-normalised matching at the cited location, run E2 falsifiers
//! by wai itself (`command=... expect_fail_for=...` via sh -c, pipes drained,
//! timeout), collect and SHA-256 hash-lock the falsifier's test files plus
//! skip-marker files, and split gate-view evaluation into blocking failures
//! vs non-blocking notes (E1-verified, E3-agreed, or E0 notes).
//! Rationale: severity labels were self-declared counts; per-finding
//! structure lets the gates block only findings wai itself could verify —
//! E1 quotes at the fix-review exit, E2 falsifiers executed at the verify
//! step (confirm/demote) and re-run at the fix-review exit (must pass),
//! E3 agreement between two reviews — while demoting failed checks to E0
//! without ever blocking, and keeps count-only reviews loading unchanged.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Fence opening a findings block: ```egrp-findings\n{json}\n```.
const FINDINGS_FENCE: &str = "```egrp-findings";

/// A parsed findings block: `{"findings": [...]}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct FindingsBlock {
    pub(crate) findings: Vec<Finding>,
}

/// One review finding (incitaciones record, EGRP v0.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Finding {
    pub(crate) id: String,
    pub(crate) severity: Severity,
    pub(crate) location: Location,
    /// G9 finding kind: what the claim is about.
    pub(crate) kind: FindingKind,
    /// Evidence level; E1 = quote mechanically checkable by wai, E2 =
    /// executable falsifier run by wai (wai-vqd8.4), E3 = second-reviewer
    /// agreement (wai-vqd8.14).
    pub(crate) evidence_level: EvidenceLevel,
    /// Quote / falsifier. For E1 the quote must occur at the cited location.
    /// For E2 it encodes an executable falsifier:
    /// `command=<shell cmd> expect_fail_for=<reason substring>`, optionally
    /// followed by `falsifier_files: <path> [<path>...]` naming the test
    /// files the command runs (they are SHA-256 hash-locked at E2
    /// confirmation, wai-vqd8.23). The command must exit non-zero at HEAD
    /// with `reason` in its combined stdout/stderr and pass after the fix.
    /// Malformed evidence is reported as a note and treated E0 — never
    /// blocking.
    pub(crate) evidence: String,
    pub(crate) status: FindingStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) resolution: Option<String>,
}

/// Where the finding's evidence lives (project-root-relative path + line).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Location {
    pub(crate) path: String,
    pub(crate) line: u32,
}

/// Finding severity (EGRP G4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Severity {
    Critical,
    High,
    Medium,
    Low,
}

/// G9 finding kind: presence (claim true), false-statement (claim wrong),
/// absence (claim something is missing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum FindingKind {
    Presence,
    FalseStatement,
    Absence,
}

/// Evidence level E0–E3. E1 quotes verify at the cited location; E2
/// falsifiers are executed by wai (wai-vqd8.4); E3 is second-reviewer
/// agreement via the finding-set overlap (wai-vqd8.14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum EvidenceLevel {
    #[serde(rename = "E0")]
    E0,
    #[serde(rename = "E1")]
    E1,
    #[serde(rename = "E2")]
    E2,
    #[serde(rename = "E3")]
    E3,
}

/// Resolution status of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum FindingStatus {
    Open,
    Resolved,
    Deferred,
}

impl Severity {
    /// Whether the severity blocks when unresolved with verified evidence.
    pub(crate) fn is_high_plus(self) -> bool {
        matches!(self, Severity::Critical | Severity::High)
    }
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Severity::Critical => "critical",
            Severity::High => "high",
            Severity::Medium => "medium",
            Severity::Low => "low",
        };
        f.write_str(s)
    }
}

impl std::fmt::Display for EvidenceLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            EvidenceLevel::E0 => "E0",
            EvidenceLevel::E1 => "E1",
            EvidenceLevel::E2 => "E2",
            EvidenceLevel::E3 => "E3",
        };
        f.write_str(s)
    }
}

/// Parse the `egrp-findings` fenced JSON block from artifact content.
/// Count-only reviews (no block) parse as empty — backward compatible. A
/// present but malformed block is an error the caller reports as a note.
pub(crate) fn parse_findings(content: &str) -> Result<Vec<Finding>, String> {
    let Some(start) = content.find(FINDINGS_FENCE) else {
        return Ok(Vec::new());
    };
    let after_fence = &content[start + FINDINGS_FENCE.len()..];
    let Some(end) = after_fence.find("```") else {
        return Err("unclosed egrp-findings fence".to_string());
    };
    let json = after_fence[..end].trim();
    serde_json::from_str::<FindingsBlock>(json)
        .map(|b| b.findings)
        .map_err(|e| format!("invalid egrp-findings JSON: {e}"))
}

/// Serialize findings back into the fenced block form.
// Used by round-trip tests today; production writers arrive with the
// evidence-gate slices (wai-vqd8.4/.22).
#[allow(dead_code)]
pub(crate) fn serialize_findings(findings: &[Finding]) -> String {
    let block = FindingsBlock {
        findings: findings.to_vec(),
    };
    let json = serde_json::to_string(&block).unwrap_or_else(|_| "{}".to_string());
    format!("{FINDINGS_FENCE}\n{json}\n```")
}

/// Outcome of an E1 quote check.
pub(crate) struct E1Outcome {
    /// True when the quote was found at the cited location (±2 lines).
    pub(crate) checked: bool,
    /// Human-readable detail for gate notes.
    pub(crate) detail: String,
}

/// Verify an E1 finding: its `evidence` quote must occur at the cited
/// location in the working tree (project_root + location.path),
/// whitespace-normalised on both sides (all whitespace runs collapse to a
/// single space, so line breaks and indentation drift do not matter).
pub(crate) fn verify_e1(finding: &Finding, project_root: &Path) -> E1Outcome {
    let path = project_root.join(&finding.location.path);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return E1Outcome {
            checked: false,
            detail: format!("evidence file {} unreadable", finding.location.path),
        };
    };
    let (needle, _) = normalise(&finding.evidence);
    if needle.trim().is_empty() {
        return E1Outcome {
            checked: false,
            detail: "empty evidence quote".to_string(),
        };
    }
    let (haystack, line_of) = normalise(&text);
    let Some(pos) = haystack.find(&needle) else {
        return E1Outcome {
            checked: false,
            detail: format!("quote not found in {}", finding.location.path),
        };
    };
    let cited = finding.location.line;
    let found = line_of.get(pos).copied().unwrap_or(cited);
    if found.abs_diff(cited) <= 2 {
        E1Outcome {
            checked: true,
            detail: format!("quote verified at {}:{found}", finding.location.path),
        }
    } else {
        E1Outcome {
            checked: false,
            detail: format!(
                "quote found at line {found} but cited line {cited} in {}",
                finding.location.path
            ),
        }
    }
}

/// Collapse every whitespace run to a single space; also return the 1-based
/// source line each normalised char came from (collapsed runs map to the
/// line of their first whitespace char).
fn normalise(text: &str) -> (String, Vec<u32>) {
    let (mut out, mut lines) = (String::with_capacity(text.len()), Vec::new());
    let (mut line, mut in_ws) = (1u32, false);
    for ch in text.chars() {
        if ch == '\n' {
            line += 1;
        }
        if ch.is_whitespace() {
            if !in_ws {
                out.push(' ');
                lines.push(line);
                in_ws = true;
            }
        } else {
            out.push(ch);
            lines.push(line);
            in_ws = false;
        }
    }
    (out, lines)
}

/// Gate-view evaluation of a review's findings (wai-vqd8.3): open high+
/// findings whose E1 quote verifies BLOCK at the fix-review exit; failed E1
/// checks demote the finding to E0 (note only); open high+ findings without
/// checked E1 evidence are notes. E0 findings never block.
pub(crate) struct FindingsEval {
    pub(crate) blocking: Vec<String>,
    pub(crate) notes: Vec<String>,
}

/// One finding's gate-view decision (wai-vqd8.3).
enum Disposition {
    /// Open high+ with machine-checked, verifying evidence.
    Block(String),
    /// Non-blocking observation (failed check demoted to E0, unchecked
    /// open high+ finding).
    Note(String),
    /// Not gate-relevant (low severity, resolved, deferred).
    Ignore,
}

/// Per-finding disposition: open high+ E1 findings with a verifying quote
/// block; failed E1 checks demote to a note; everything else is ignored or
/// noted without ever blocking.
fn disposition(f: &Finding, review: &str, project_root: &Path) -> Disposition {
    if !(f.severity.is_high_plus() && f.status == FindingStatus::Open) {
        return Disposition::Ignore;
    }
    if f.evidence_level != EvidenceLevel::E1 {
        return Disposition::Note(format!(
            "note: review '{review}' finding '{}' is {} + open but evidence_level is {} \
             (not machine-checked) — non-blocking",
            f.id, f.severity, f.evidence_level
        ));
    }
    let outcome = verify_e1(f, project_root);
    if outcome.checked {
        Disposition::Block(format!(
            "review '{review}' finding '{}' ({} + open) cites VERIFIED E1 evidence ({}) — \
             mark it resolved (with a re-review) or fix it before advancing",
            f.id, f.severity, outcome.detail
        ))
    } else {
        Disposition::Note(format!(
            "note: review '{review}' finding '{}' E1 check FAILED ({}) — \
             demoted to E0, non-blocking",
            f.id, outcome.detail
        ))
    }
}

/// Gate-view evaluation with E3 agreement (wai-vqd8.4): findings in
/// `agreed` — matched by the finding-set overlap against a second review —
/// block when open + high+ even without machine-checked E1, per the G2
/// prose-lens rule (E1 + E3). Their uncheckable-evidence notes are replaced
/// by the block.
pub(crate) fn evaluate_findings_with_agreement(
    findings: &[Finding],
    review: &str,
    project_root: &Path,
    agreed: &[String],
) -> FindingsEval {
    let mut eval = FindingsEval {
        blocking: Vec::new(),
        notes: Vec::new(),
    };
    for f in findings {
        let is_agreed =
            agreed.contains(&f.id) && f.severity.is_high_plus() && f.status == FindingStatus::Open;
        if is_agreed {
            eval.blocking.push(format!(
                "review '{review}' finding '{}' ({} + open) is E3-agreed — an independent \
                 second review reports the same defect — resolve it (with a re-review) \
                 before advancing",
                f.id, f.severity
            ));
            continue;
        }
        match disposition(f, review, project_root) {
            Disposition::Block(m) => eval.blocking.push(m),
            Disposition::Note(m) => eval.notes.push(m),
            Disposition::Ignore => {}
        }
    }
    eval
}

// ─── E2 falsifiers run by wai (wai-vqd8.4, EGRP G4/G2) ────────────────────────

/// An E2 falsifier parsed from a finding's `evidence` field.
#[derive(Debug)]
pub(crate) struct Falsifier {
    /// Shell command run via `sh -c` in the project root.
    pub(crate) command: String,
    /// Substring that must appear in the command's combined output when it
    /// fails at HEAD.
    pub(crate) expect_fail_for: String,
}

/// Parse `command=<shell cmd> expect_fail_for=<reason substring>` — the E2
/// evidence format (see [`Finding::evidence`]). `command=` opens the shell
/// command, which ends at the first ` expect_fail_for=` separator; the
/// reason substring ends at a following ` falsifier_files:` token (the
/// hash-protected file list, wai-vqd8.23) and is trimmed. Missing or empty
/// parts are errors the caller reports as a note (the finding is treated
/// E0, never blocking).
pub(crate) fn parse_falsifier(evidence: &str) -> Result<Falsifier, String> {
    const SEP: &str = " expect_fail_for=";
    const FILES: &str = " falsifier_files:";
    let pos = evidence
        .find("command=")
        .ok_or("missing `command=<shell cmd>`")?;
    let rest = &evidence[pos + "command=".len()..];
    let sep = rest
        .find(SEP)
        .ok_or("missing ` expect_fail_for=<reason>`")?;
    let reason_raw = &rest[sep + SEP.len()..];
    let reason_raw = match reason_raw.find(FILES) {
        Some(i) => &reason_raw[..i],
        None => reason_raw,
    };
    let command = rest[..sep].trim();
    let reason = reason_raw.trim();
    if command.is_empty() {
        return Err("empty `command=`".to_string());
    }
    if reason.is_empty() {
        return Err("empty `expect_fail_for=<reason>`".to_string());
    }
    Ok(Falsifier {
        command: command.to_string(),
        expect_fail_for: reason.to_string(),
    })
}

/// How a falsifier run ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FalsifierExit {
    /// Exited with code 0.
    Passed,
    /// Exited non-zero.
    Failed,
    /// Did not exit within the deadline; killed and reaped.
    TimedOut,
    /// Could not be spawned at all.
    Unrunnable,
}

/// Outcome of one falsifier run: how it ended plus its combined
/// stdout/stderr (pipes drained, oracle-execution style).
pub(crate) struct FalsifierRun {
    pub(crate) exit: FalsifierExit,
    pub(crate) output: String,
}

impl FalsifierRun {
    /// E2 confirmation test: the falsifier FAILED (exit != 0) at HEAD and
    /// its combined output contains the claimed reason substring.
    pub(crate) fn fails_with(&self, reason: &str) -> bool {
        self.exit == FalsifierExit::Failed && self.output.contains(reason)
    }

    /// Why a falsifier did not confirm its finding as E2 at HEAD.
    pub(crate) fn reject_reason(&self, falsifier: &Falsifier) -> String {
        match self.exit {
            FalsifierExit::Passed => "falsifier PASSES at HEAD — rejected as not-E2".to_string(),
            FalsifierExit::Failed => format!(
                "falsifier failed without the claimed reason '{}'",
                falsifier.expect_fail_for
            ),
            FalsifierExit::TimedOut => "falsifier timed out".to_string(),
            FalsifierExit::Unrunnable => format!("falsifier could not run ({})", self.output),
        }
    }
}

/// Falsifier wall-clock budget; a hung falsifier is killed and reaped so it
/// cannot outlive the gate (matches the pipeline's tests-pass oracle).
const FALSIFIER_TIMEOUT_SECS: u64 = 300;

/// Drain both output pipes on background threads so a chatty falsifier
/// cannot fill the OS pipe buffers and block on write while the deadline is
/// polled; killing the child closes the pipes at EOF.
fn drain_falsifier_pipes(child: &mut std::process::Child) -> Vec<std::thread::JoinHandle<Vec<u8>>> {
    use std::io::Read;
    let mut readers = Vec::new();
    if let Some(mut pipe) = child.stdout.take() {
        readers.push(std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        }));
    }
    if let Some(mut pipe) = child.stderr.take() {
        readers.push(std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        }));
    }
    readers
}

/// Poll until the falsifier exits or the deadline passes; on deadline or
/// wait error the child is killed and reaped so it cannot outlive the gate.
fn poll_falsifier_exit(
    child: &mut std::process::Child,
    deadline: std::time::Instant,
) -> FalsifierExit {
    use std::time::Duration;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                break if status.success() {
                    FalsifierExit::Passed
                } else {
                    FalsifierExit::Failed
                };
            }
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break FalsifierExit::TimedOut;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break FalsifierExit::Unrunnable;
            }
        }
    }
}

/// Run a falsifier command via `sh -c` in `project_root`: both output pipes
/// drained on background threads (execute_oracle style, gates.rs), deadline
/// polled, child killed and reaped at the deadline.
pub(crate) fn run_falsifier(falsifier: &Falsifier, project_root: &Path) -> FalsifierRun {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let spawned = Command::new("sh")
        .args(["-c", &falsifier.command])
        .current_dir(project_root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            return FalsifierRun {
                exit: FalsifierExit::Unrunnable,
                output: e.to_string(),
            };
        }
    };
    let readers = drain_falsifier_pipes(&mut child);
    let deadline = Instant::now() + Duration::from_secs(FALSIFIER_TIMEOUT_SECS);
    let exit = poll_falsifier_exit(&mut child, deadline);
    let output = readers
        .into_iter()
        .filter_map(|h| h.join().ok())
        .flatten()
        .collect::<Vec<u8>>();
    FalsifierRun {
        exit,
        output: String::from_utf8_lossy(&output).to_string(),
    }
}

// ─── protected files + evidence locks (wai-vqd8.23) ───────────────────────────

/// Path fragments that mark a file as a test file.
const TEST_FILE_MARKERS: [&str; 4] = ["tests/", "test/", "_test.", "spec."];

fn is_test_path(path: &str) -> bool {
    TEST_FILE_MARKERS.iter().any(|m| path.contains(m))
}

/// Trim quoting/punctuation noise off a candidate path token.
fn strip_token(token: &str) -> &str {
    token.trim_matches(|c: char| matches!(c, ',' | ';' | '"' | '\'' | '`' | '(' | ')'))
}

/// Test-file paths named in a finding's evidence: explicit
/// `falsifier_files: <path>...` entries (the reviewer-facing convention the
/// tdd-ro5 review prompt asks for), plus any whitespace token containing a
/// test-path marker.
fn falsifier_file_paths(evidence: &str) -> Vec<String> {
    let mut paths = Vec::new();
    if let Some((_, rest)) = evidence.split_once("falsifier_files:") {
        for raw in rest.split_whitespace() {
            let token = strip_token(raw);
            if token.contains('=') {
                break;
            }
            if token.contains('/') {
                paths.push(token.to_string());
            }
        }
    }
    for raw in evidence.split_whitespace() {
        let token = strip_token(raw);
        if token.contains('/') && is_test_path(token) {
            paths.push(token.to_string());
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

/// The files an E2 finding's falsifier depends on (wai-vqd8.23): the file
/// cited in `location` plus every existing test-file path named in the
/// evidence. Paths that do not exist under `project_root` drop out.
pub(crate) fn protected_files(finding: &Finding, project_root: &Path) -> Vec<std::path::PathBuf> {
    let mut rels = vec![finding.location.path.clone()];
    rels.extend(falsifier_file_paths(&finding.evidence));
    rels.sort();
    rels.dedup();
    rels.into_iter()
        .filter(|rel| project_root.join(rel).is_file())
        .map(std::path::PathBuf::from)
        .collect()
}

/// Whether the file's language carries skip markers we track (mirrors
/// gates_skips' detection).
fn is_skip_language(file: &str) -> bool {
    matches!(
        file.rsplit('.').next(),
        Some("rs")
            | Some("py")
            | Some("js")
            | Some("ts")
            | Some("jsx")
            | Some("tsx")
            | Some("mjs")
            | Some("jl")
    )
}

/// Skip-marker tokens per language (mirrors gates_skips' marker kinds).
fn has_marker_token(line: &str, file: &str) -> bool {
    let ext = file.rsplit('.').next().unwrap_or("");
    let has = |t: &str| line.contains(t);
    match ext {
        "py" => has("@pytest.mark.skip") || has("@pytest.mark.xfail"),
        "rs" => has("#[ignore"),
        "js" | "ts" | "jsx" | "tsx" | "mjs" => has(".skip(") || has("xit(") || has("xdescribe("),
        "jl" => has("@test_skip") || has("@test_broken"),
        _ => false,
    }
}

/// Whether `file`'s working-tree diff ADDS a skip marker line (mirrors
/// gates_skips' added-line detection).
fn adds_skip_marker(project_root: &Path, file: &str) -> bool {
    let Ok(output) = std::process::Command::new("git")
        .args(["diff", "-U0", "HEAD", "--", file])
        .current_dir(project_root)
        .output()
    else {
        return false;
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|l| l.starts_with('+') && has_marker_token(l, file))
}

/// Files with skip-test markers ADDED in the run's working-tree diff
/// (reusing the gates_skips detection rules — git unavailable degrades to
/// an empty list, never a block). They are hash-locked alongside falsifier
/// files so a reviewer-created skip cannot be silently reworked.
pub(crate) fn skip_marker_files(project_root: &Path) -> Vec<std::path::PathBuf> {
    let Ok(output) = std::process::Command::new("git")
        .args(["diff", "--name-only", "HEAD"])
        .current_dir(project_root)
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|f| is_skip_language(f) && adds_skip_marker(project_root, f))
        .map(std::path::PathBuf::from)
        .collect()
}

/// Record (or refresh) the evidence locks for one finding: SHA-256 hashes
/// of its falsifier files plus the run's skip-marker files, written under
/// `.wai/pipeline-runs/locks/` tagged for the run + finding id. Existing
/// locks for the finding are cleared first so a re-lock cannot leave stale
/// protections behind.
pub(crate) fn record_evidence_locks(
    finding: &Finding,
    run: &crate::commands::pipeline::PipelineRun,
    step: &crate::commands::pipeline::PipelineStep,
    project_root: &Path,
) {
    let mut files = protected_files(finding, project_root);
    files.extend(skip_marker_files(project_root));
    files.sort();
    files.dedup();
    super::verify::clear_evidence_locks(project_root, &run.run_id, &finding.id);
    let spec = super::verify::EvidenceSpec {
        run_id: &run.run_id,
        step_id: &step.id,
        finding_id: &finding.id,
    };
    for file in &files {
        if let Err(e) = super::verify::write_evidence_lock(project_root, &spec, file) {
            println!(
                "    note: could not hash-lock '{}' for finding '{}': {e}",
                file.display(),
                finding.id
            );
        }
    }
}

/// Protected files whose current SHA-256 differs from their evidence lock
/// (or that went missing): drift means the falsifier was edited after E2
/// confirmation (wai-vqd8.23).
fn drifted_files(project_root: &Path, locks: &[super::verify::EvidenceLock]) -> Vec<String> {
    locks
        .iter()
        .filter(|l| {
            let abs = project_root.join(&l.protected);
            !abs.is_file()
                || super::verify::artifact_hash(&abs).ok().as_deref()
                    != Some(l.lock.lock_hash.as_str())
        })
        .map(|l| l.protected.clone())
        .collect()
}

/// Outcome of the fix-review-exit E2 falsifier re-check (wai-vqd8.4/.23).
pub(crate) enum E2Check {
    /// Confirmed at first sight: the falsifier failed at HEAD with the
    /// claimed reason; the falsifier files are now hash-locked.
    ConfirmedNow,
    /// The protected falsifier passes after fixes: locks refreshed (re-lock).
    VerifiedFixed,
    /// Still failing with an existing lock; carries the drifted protected
    /// files (empty = hashes intact, the fix simply did not land).
    StillFailing(Vec<String>),
    /// Not confirmed / rejected / malformed: treated E0, never blocks.
    Demoted(String),
}

/// Run one open E2 finding's falsifier at the fix-review exit, recording or
/// refreshing its evidence locks (wai-vqd8.23): first sight confirms via a
/// fail-at-HEAD-with-reason run and locks; an existing lock demands the
/// falsifier pass now (still failing blocks) and re-locks after a verified
/// fix even when the protected hashes drifted.
pub(crate) fn e2_fix_review_check(
    finding: &Finding,
    run: &crate::commands::pipeline::PipelineRun,
    step: &crate::commands::pipeline::PipelineStep,
    project_root: &Path,
) -> E2Check {
    let falsifier = match parse_falsifier(&finding.evidence) {
        Ok(f) => f,
        Err(e) => return E2Check::Demoted(format!("malformed falsifier evidence ({e})")),
    };
    let locks = super::verify::evidence_locks(project_root, &run.run_id, &finding.id);
    let outcome = run_falsifier(&falsifier, project_root);
    if locks.is_empty() {
        if outcome.fails_with(&falsifier.expect_fail_for) {
            record_evidence_locks(finding, run, step, project_root);
            return E2Check::ConfirmedNow;
        }
        return E2Check::Demoted(outcome.reject_reason(&falsifier));
    }
    let drift = drifted_files(project_root, &locks);
    if outcome.exit == FalsifierExit::Passed {
        record_evidence_locks(finding, run, step, project_root);
        return E2Check::VerifiedFixed;
    }
    E2Check::StillFailing(drift)
}
