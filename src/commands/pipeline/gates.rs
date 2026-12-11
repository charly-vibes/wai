use super::gates_distinct_tester::{LaneSpec, spawned_lane_failures};
use super::gates_review::{
    batch_review_failures, procedural_review_failures, review_gate_failures,
};
use super::gates_skips::skip_ledger_failures;
use crate::commands::pipeline::{ApprovalGate, ProceduralGate, StructuralGate};
use miette::Result;
use owo_colors::OwoColorize;
use std::fs;
use std::path::Path;

use super::{OracleGate, PipelineDefinition, PipelineRun, PipelineStep, StepGate};

// ─── Artifact scanning helpers ────────────────────────────────────────────────

/// Severity counts read from a review artifact's frontmatter.
#[derive(Debug, Clone, Default)]
pub(super) struct SeverityCounts {
    pub(super) critical: u32,
    pub(super) high: u32,
    /// Whether the artifact declared an explicit `severity:` frontmatter.
    pub(super) declared: bool,
}

/// Batch issue-review fields (wai-vqd8.7).
#[derive(Debug, Clone, Default)]
pub(super) struct BatchFields {
    /// Tickets the batch review covered (`tickets: [id, ...]`).
    pub(super) tickets: Vec<String>,
    /// Batch outcome (`verdict: pass` or otherwise).
    pub(super) verdict: Option<String>,
}

/// Metadata about an artifact found in the project.
#[derive(Debug, Clone)]
pub(super) struct ArtifactInfo {
    pub(super) filename: String,
    pub(super) artifact_type: String,
    pub(super) reviews_target: Option<String>,
    pub(super) severity: SeverityCounts,
    pub(super) created_at: Option<String>,
    /// All frontmatter tags (claim lookup, wai-vqd8.7).
    pub(super) tags: Vec<String>,
    /// Batch-review coverage + verdict (wai-vqd8.7).
    pub(super) batch: BatchFields,
    /// Spawn session that produced the artifact (wai-vqd8.13).
    pub(super) produced_by: Option<String>,
    /// Full artifact content (egrp-findings parsing, wai-vqd8.3).
    pub(super) body: String,
}

/// Parsed frontmatter fields relevant to gate evaluation.
#[derive(Default)]
pub(super) struct Frontmatter {
    pub(super) tags: Vec<String>,
    pub(super) reviews: Option<String>,
    /// Batch-review coverage (wai-vqd8.7): `tickets: [id, ...]` flow sequence.
    pub(super) tickets: Vec<String>,
    /// Batch-review outcome (wai-vqd8.7): `verdict: pass` (or otherwise).
    pub(super) verdict: Option<String>,
    /// Spawn binding (wai-vqd8.13): `produced_by: <session>`.
    pub(super) produced_by: Option<String>,
    pub(super) severity_critical: u32,
    pub(super) severity_high: u32,
    /// Whether a `severity:` frontmatter was present at all (wai-vqd8.26):
    /// a missing severity must never parse as zero findings.
    pub(super) severity_declared: bool,
}

/// Parse frontmatter fields from artifact content.
pub(super) fn parse_frontmatter(content: &str) -> Frontmatter {
    let body = content.trim_start();
    if !body.starts_with("---") {
        return Frontmatter::default();
    }
    let rest = &body[3..];
    let end = rest
        .find("\n---")
        .unwrap_or(rest.find("\r\n---").unwrap_or(rest.len()));
    let fm_block = &rest[..end];

    let mut fm = Frontmatter::default();
    for line in fm_block.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("tags:") {
            fm.tags = parse_flow_seq(value);
        } else if let Some(value) = line.strip_prefix("reviews:") {
            fm.reviews = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("tickets:") {
            fm.tickets = parse_flow_seq(value);
        } else if let Some(value) = line.strip_prefix("verdict:") {
            fm.verdict = non_empty_field(value);
        } else if let Some(value) = line.strip_prefix("produced_by:") {
            fm.produced_by = non_empty_field(value);
        } else if let Some(value) = line.strip_prefix("severity:") {
            parse_severity(&mut fm, value);
        }
    }
    fm
}

/// Trimmed scalar field; empty values parse as absent.
fn non_empty_field(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Parse a flow sequence value: `[a, b]`.
fn parse_flow_seq(value: &str) -> Vec<String> {
    let value = value.trim();
    if !value.starts_with('[') {
        return Vec::new();
    }
    let inner = value.trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Parse a `severity:` flow mapping value: `{critical: 0, high: 1}`.
fn parse_severity(fm: &mut Frontmatter, value: &str) {
    fm.severity_declared = true;
    let value = value.trim();
    let inner = value.trim_start_matches('{').trim_end_matches('}');
    for pair in inner.split(',') {
        let parts: Vec<&str> = pair.splitn(2, ':').collect();
        if parts.len() == 2 {
            let key = parts[0].trim();
            let val: u32 = parts[1].trim().parse().unwrap_or(0);
            match key {
                "critical" => fm.severity_critical = val,
                "high" => fm.severity_high = val,
                _ => {}
            }
        }
    }
}

/// Find all artifacts in the project tagged with the given run ID and step ID.
pub(super) fn find_step_artifacts(
    project_root: &Path,
    run_id: &str,
    step_id: &str,
) -> Vec<ArtifactInfo> {
    let projects = crate::config::projects_dir(project_root);
    let run_tag = format!("pipeline-run:{}", run_id);
    let step_tag = format!("pipeline-step:{}", step_id);

    let mut artifacts = Vec::new();

    // Walk all project directories
    let Ok(entries) = fs::read_dir(&projects) else {
        return artifacts;
    };
    for entry in entries.flatten() {
        let project_dir = entry.path();
        if project_dir.is_dir() {
            collect_artifacts_from_project(&project_dir, &run_tag, Some(&step_tag), &mut artifacts);
        }
    }
    artifacts
}

/// Artifact-type directories scanned by [`find_step_artifacts`].
const ARTIFACT_DIRS: [(&str, &str); 5] = [
    ("research", "research"),
    ("plans", "plan"),
    ("designs", "design"),
    ("handoffs", "handoff"),
    ("reviews", "review"),
];

pub(super) fn collect_artifacts_from_project(
    project_dir: &Path,
    run_tag: &str,
    step_tag: Option<&str>,
    artifacts: &mut Vec<ArtifactInfo>,
) {
    // Check each artifact type directory
    for (dir_name, art_type) in &ARTIFACT_DIRS {
        let dir = project_dir.join(dir_name);
        if !dir.exists() {
            continue;
        }
        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        for file_entry in files.flatten() {
            let path = file_entry.path();
            if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let fm = parse_frontmatter(&content);
            if !fm.tags.contains(&run_tag.to_string()) {
                continue;
            }
            // `None` matches on the run tag alone (run-wide scans); `Some`
            // additionally requires the step tag (step-scoped scans).
            if let Some(step_tag) = step_tag
                && !fm.tags.contains(&step_tag.to_string())
            {
                continue;
            }
            artifacts.push(artifact_info(&path, art_type, &fm, &content));
        }
    }
}

fn artifact_info(path: &Path, art_type: &str, fm: &Frontmatter, content: &str) -> ArtifactInfo {
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();

    // Use file modification time as creation proxy
    let created_at = fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());

    ArtifactInfo {
        filename,
        artifact_type: art_type.to_string(),
        reviews_target: fm.reviews.clone(),
        severity: SeverityCounts {
            critical: fm.severity_critical,
            high: fm.severity_high,
            declared: fm.severity_declared,
        },
        created_at,
        tags: fm.tags.clone(),
        batch: BatchFields {
            tickets: fm.tickets.clone(),
            verdict: fm.verdict.clone(),
        },
        produced_by: fm.produced_by.clone(),
        body: content.to_string(),
    }
}

/// Find all artifact file paths tagged with the given run ID and step ID.
///
/// Similar to [`find_step_artifacts`] but returns full `PathBuf`s suitable for
/// passing to [`write_artifact_lock`].
pub(super) fn find_step_artifact_paths(
    project_root: &Path,
    run_id: &str,
    step_id: &str,
) -> Vec<std::path::PathBuf> {
    let projects = crate::config::projects_dir(project_root);
    let run_tag = format!("pipeline-run:{}", run_id);
    let step_tag = format!("pipeline-step:{}", step_id);

    let mut paths = Vec::new();

    let Ok(entries) = fs::read_dir(&projects) else {
        return paths;
    };
    for entry in entries.flatten() {
        let project_dir = entry.path();
        if !project_dir.is_dir() {
            continue;
        }
        for dir_name in &["research", "plans", "designs", "handoffs", "reviews"] {
            let dir = project_dir.join(dir_name);
            if !dir.exists() {
                continue;
            }
            let Ok(files) = fs::read_dir(&dir) else {
                continue;
            };
            for file_entry in files.flatten() {
                let path = file_entry.path();
                if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let Ok(content) = fs::read_to_string(&path) else {
                    continue;
                };
                let fm = parse_frontmatter(&content);
                if fm.tags.contains(&run_tag) && fm.tags.contains(&step_tag) {
                    paths.push(path);
                }
            }
        }
    }
    paths.sort();
    paths
}

/// Check whether a coverage manifest artifact exists for the given step.
///
/// A coverage manifest is a `.md` file in any project's `reviews/` directory
/// whose frontmatter contains the tag `coverage-manifest:<step_id>`.
pub(super) fn has_coverage_manifest(project_root: &Path, step_id: &str) -> bool {
    let projects = crate::config::projects_dir(project_root);
    let target_tag = format!("coverage-manifest:{}", step_id);

    let Ok(entries) = fs::read_dir(&projects) else {
        return false;
    };
    for entry in entries.flatten() {
        let project_dir = entry.path();
        if !project_dir.is_dir() {
            continue;
        }
        let reviews_dir = project_dir.join("reviews");
        if !reviews_dir.exists() {
            continue;
        }
        let Ok(files) = fs::read_dir(&reviews_dir) else {
            continue;
        };
        for file_entry in files.flatten() {
            let path = file_entry.path();
            if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let fm = parse_frontmatter(&content);
            if fm.tags.contains(&target_tag) {
                return true;
            }
        }
    }
    false
}

// ─── Gate evaluation ──────────────────────────────────────────────────────────

/// Evaluate all configured gates for the current step. Returns a list of
/// failure messages. Empty list means all gates passed.
pub(super) fn evaluate_gates(
    gate: &StepGate,
    step: &PipelineStep,
    run: &PipelineRun,
    _definition: &PipelineDefinition,
    project_root: &Path,
) -> Result<Vec<String>> {
    let step_artifacts = find_step_artifacts(project_root, &run.run_id, &step.id);

    // Tier 1: Structural
    if let Some(sg) = &gate.structural
        && let Some(f) = non_empty(structural_failures(sg, step, &step_artifacts))
    {
        return Ok(f);
    }

    // Tier 2: Procedural
    if let Some(pg) = &gate.procedural
        && let Some(f) = non_empty(procedural_gate_failures(pg, step, run, project_root))
    {
        return Ok(f);
    }

    // Tier 3: Coverage
    if let Some(ref cg) = gate.coverage
        && cg.require_input_manifest
        && !has_coverage_manifest(project_root, &step.id)
    {
        return Ok(vec![format!(
            "Coverage gate not satisfied. Create a coverage manifest (type: review, tag: coverage-manifest:{}) listing all inputs addressed.",
            step.id
        )]);
    }

    // Tier 4: Approval — evaluated before oracles. Oracles can run for
    // minutes; burning that wall-time when the human checkpoint is still
    // unsatisfied wedges callers that wrap `wai pipeline next` in a timeout.
    if let Some(ag) = &gate.approval
        && ag.required
        && let Some(f) = non_empty(approval_failures(ag, run, step, &step_artifacts))
    {
        return Ok(f);
    }

    // Tier 5: Oracles
    let mut failures = Vec::new();
    for oracle in &gate.oracles {
        let oracle_failures = run_oracle(oracle, &step_artifacts, project_root)?;
        failures.extend(oracle_failures);
    }

    Ok(failures)
}

/// First failure list worth returning: `None` when the tier passed (empty).
fn non_empty(failures: Vec<String>) -> Option<Vec<String>> {
    (!failures.is_empty()).then_some(failures)
}

/// Tier 2 — procedural: review presence, review-gate checks, the spawned
/// lane gate, the skip ledger, and the batch-review claim gate, evaluated in
/// gate order. The skip ledger and batch review report cumulatively; the
/// earlier checks short-circuit on first failure.
fn procedural_gate_failures(
    pg: &ProceduralGate,
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Vec<String> {
    let step_artifacts = find_step_artifacts(project_root, &run.run_id, &step.id);
    if pg.require_review
        && let Some(f) = non_empty(procedural_review_failures(pg, &step_artifacts))
    {
        return f;
    }
    if (pg.require_step_review || pg.require_resolved_review)
        && let Some(f) = non_empty(review_gate_failures(pg, step, run, project_root))
    {
        return f;
    }
    let lane_req = pg
        .require_spawned_lane
        .as_deref()
        .or_else(|| pg.requires_distinct_tester().then_some("test"));
    if let Some(lane) = lane_req
        && let Some(f) = non_empty(spawned_lane_failures(
            step,
            run,
            project_root,
            &LaneSpec {
                lane,
                bind_artifact_kind: (lane != "test").then_some(lane),
            },
        ))
    {
        return f;
    }
    let mut failures = Vec::new();
    if pg.skip_ledger {
        failures.extend(skip_ledger_failures(step, project_root));
    }
    if pg.require_batch_review {
        failures.extend(batch_review_failures(step, run, project_root));
    }
    failures
}

/// Tier 1 — structural: minimum artifact count per type.
fn structural_failures(
    sg: &StructuralGate,
    step: &PipelineStep,
    step_artifacts: &[ArtifactInfo],
) -> Vec<String> {
    let matching: Vec<_> = if sg.types.is_empty() {
        step_artifacts.to_vec()
    } else {
        step_artifacts
            .iter()
            .filter(|a| sg.types.contains(&a.artifact_type))
            .cloned()
            .collect()
    };
    if matching.len() >= sg.min_artifacts {
        return Vec::new();
    }
    let type_desc = if sg.types.is_empty() {
        String::new()
    } else {
        format!(" {} ", sg.types.join("/"))
    };
    vec![format!(
        "Step '{}' requires at least {} {}artifact(s). Found {}.",
        step.id,
        sg.min_artifacts,
        type_desc,
        matching.len()
    )]
}

/// Tier 5 — approval: an approval must exist and predate every artifact.
fn approval_failures(
    ag: &ApprovalGate,
    run: &PipelineRun,
    step: &PipelineStep,
    step_artifacts: &[ArtifactInfo],
) -> Vec<String> {
    let step_id = &step.id;
    match run.approvals.get(step_id) {
        None => {
            let msg = ag
                .message
                .as_deref()
                .unwrap_or("This step requires human approval.");
            vec![format!("{} Run 'wai pipeline approve' when ready.", msg)]
        }
        Some(approval_ts) => {
            // Check if any artifact was created after approval
            for artifact in step_artifacts {
                if let Some(ref created) = artifact.created_at
                    && created.as_str() > approval_ts.as_str()
                {
                    return vec![format!(
                        "Approval invalidated — artifact '{}' created after approval. Run 'wai pipeline approve' again.",
                        artifact.filename
                    )];
                }
            }
            Vec::new()
        }
    }
}

// ─── Oracle helpers ───────────────────────────────────────────────────────────

/// Run an oracle gate check. Returns failure messages (empty = passed).
pub(super) fn run_oracle(
    oracle: &OracleGate,
    artifacts: &[ArtifactInfo],
    project_root: &Path,
) -> Result<Vec<String>> {
    let mut failures = Vec::new();

    // Resolve the oracle command
    let command = if let Some(ref cmd) = oracle.command {
        cmd.clone()
    } else {
        // Name-based resolution from .wai/resources/oracles/
        resolve_oracle_command(&oracle.name, project_root)?
    };

    let timeout_secs = oracle.timeout.unwrap_or(30);
    let scope = oracle.scope.as_deref().unwrap_or("artifact");
    let applicable: Vec<_> = artifacts
        .iter()
        .filter(|a| a.artifact_type != "review")
        .collect();

    if scope == "all" {
        // Single invocation with all artifact paths
        if applicable.is_empty() {
            return Ok(failures);
        }
        let projects = crate::config::projects_dir(project_root);
        let paths: Vec<String> = applicable
            .iter()
            .filter_map(|a| find_artifact_path(&projects, &a.filename))
            .collect();
        if !paths.is_empty() {
            let args: Vec<&str> = paths.iter().map(String::as_str).collect();
            push_oracle_failure(
                &mut failures,
                oracle,
                None,
                execute_oracle(&command, &args, timeout_secs)?,
            );
        }
    } else {
        // Per-artifact invocation
        let projects = crate::config::projects_dir(project_root);
        for artifact in &applicable {
            let Some(path) = find_artifact_path(&projects, &artifact.filename) else {
                continue;
            };
            push_oracle_failure(
                &mut failures,
                oracle,
                Some(&artifact.filename),
                execute_oracle(&command, &[&path], timeout_secs)?,
            );
        }
    }

    Ok(failures)
}

/// Convert an oracle outcome into a gate-failure message and record it.
fn push_oracle_failure(
    failures: &mut Vec<String>,
    oracle: &OracleGate,
    artifact: Option<&str>,
    outcome: OracleOutcome,
) {
    let message = match outcome {
        OracleOutcome::Passed => return,
        OracleOutcome::Failed(err) => match artifact {
            Some(filename) => {
                format!(
                    "Oracle '{}' failed for '{}': {}",
                    oracle.name, filename, err
                )
            }
            None => format!("Oracle '{}' failed: {}", oracle.name, err),
        },
        OracleOutcome::TimedOut(secs) => {
            format!(
                "Oracle '{}' timed out after {}s (killed)",
                oracle.name, secs
            )
        }
    };
    failures.push(message);
}

/// Resolve oracle name to an executable path in .wai/resources/oracles/.
pub(super) fn resolve_oracle_command(name: &str, project_root: &Path) -> Result<String> {
    let oracles_dir = crate::config::wai_dir(project_root)
        .join("resources")
        .join("oracles");
    // Probe order: exact name, .sh, .py
    for suffix in &["", ".sh", ".py"] {
        let path = oracles_dir.join(format!("{}{}", name, suffix));
        if path.exists() {
            return Ok(path.to_string_lossy().to_string());
        }
    }
    Err(miette::miette!(
        "Oracle '{}' not found in {}",
        name,
        oracles_dir.display()
    ))
}

/// Outcome of an oracle execution.
#[derive(Debug)]
pub(super) enum OracleOutcome {
    /// Exited with code 0.
    Passed,
    /// Exited non-zero; carries the trimmed stderr (or exit-code text).
    Failed(String),
    /// Did not exit within the configured timeout; process killed and reaped.
    TimedOut(u64),
}

/// Spawn an oracle command with both output pipes captured.
fn spawn_oracle(command: &str, args: &[&str]) -> Result<std::process::Child> {
    use std::process::{Command, Stdio};

    let mut cmd = Command::new(command);
    cmd.args(args);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.spawn()
        .map_err(|e| miette::miette!("Failed to execute oracle '{}': {}", command, e))
}

/// Drain both pipes on background threads so a chatty oracle cannot fill the
/// OS pipe buffers and block on write while the deadline is polled. Returns
/// the join handles; killing the child closes the pipes at EOF.
fn drain_oracle_pipes(
    child: &mut std::process::Child,
) -> (
    std::thread::JoinHandle<Vec<u8>>,
    std::thread::JoinHandle<Vec<u8>>,
) {
    use std::io::Read;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    (stdout_reader, stderr_reader)
}

/// Poll until the oracle exits, the deadline passes, or wait fails. On
/// deadline or error the child is killed and reaped so it cannot outlive the
/// gate. Returns its exit status (None on timeout/error) and any wait error.
fn poll_oracle_exit(
    child: &mut std::process::Child,
    deadline: Option<std::time::Instant>,
) -> (Option<std::process::ExitStatus>, Option<std::io::Error>) {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return (Some(status), None),
            Ok(None) => {
                if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return (None, None);
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => {
                // Best-effort cleanup so the oracle cannot outlive the call.
                let _ = child.kill();
                let _ = child.wait();
                return (None, Some(e));
            }
        }
    }
}

/// Map a poll result to the oracle outcome.
fn oracle_outcome(
    status: Option<std::process::ExitStatus>,
    stderr: &[u8],
    timeout_secs: u64,
) -> OracleOutcome {
    let Some(status) = status else {
        // Deadline exceeded: the oracle was killed and reaped.
        return OracleOutcome::TimedOut(timeout_secs);
    };
    if status.success() {
        return OracleOutcome::Passed;
    }
    let stderr = String::from_utf8_lossy(stderr).trim().to_string();
    OracleOutcome::Failed(if stderr.is_empty() {
        format!("exit code {}", status.code().unwrap_or(-1))
    } else {
        stderr
    })
}

/// Execute an oracle command with arguments. A timeout of 0 waits
/// indefinitely; any other value kills and reaps the oracle at the deadline
/// and yields [`OracleOutcome::TimedOut`].
pub(super) fn execute_oracle(
    command: &str,
    args: &[&str],
    timeout_secs: u64,
) -> Result<OracleOutcome> {
    use std::time::{Duration, Instant};

    let mut child = spawn_oracle(command, args)?;
    let (stdout_reader, stderr_reader) = drain_oracle_pipes(&mut child);

    let deadline = (timeout_secs > 0).then(|| Instant::now() + Duration::from_secs(timeout_secs));
    let (status, wait_err) = poll_oracle_exit(&mut child, deadline);

    // Reap the drain threads; killing the child closes the pipes at EOF.
    let _ = stdout_reader.join();
    let stderr = stderr_reader.join().unwrap_or_default();

    if let Some(e) = wait_err {
        return Err(miette::miette!("Oracle execution failed: {}", e));
    }
    Ok(oracle_outcome(status, &stderr, timeout_secs))
}

/// Find the absolute path of an artifact by filename, searching all project artifact directories.
fn find_artifact_path(projects_dir: &Path, filename: &str) -> Option<String> {
    let Ok(entries) = fs::read_dir(projects_dir) else {
        return None;
    };
    for entry in entries.flatten() {
        let project_dir = entry.path();
        if !project_dir.is_dir() {
            continue;
        }
        for dir_name in &["research", "plans", "designs", "handoffs", "reviews"] {
            let path = project_dir.join(dir_name).join(filename);
            if path.exists() {
                return Some(path.to_string_lossy().to_string());
            }
        }
    }
    None
}

// ─── Display helpers ──────────────────────────────────────────────────────────

/// Format a one-line gate summary for a step.
pub(super) fn format_gate_summary(gate: &Option<StepGate>) -> String {
    let Some(g) = gate else {
        return String::new();
    };
    let mut parts = Vec::new();
    if g.structural.is_some() {
        parts.push("structural");
    }
    if let Some(p) = &g.procedural {
        parts.push("procedural");
        if p.requires_distinct_tester() {
            parts.push("distinct-tester");
        }
        if p.require_spawned_lane.is_some() {
            parts.push("spawned-lane");
        }
        if p.skip_ledger {
            parts.push("skip-ledger");
        }
        if p.require_batch_review {
            parts.push("batch-review");
        }
    }
    if g.coverage.is_some() {
        parts.push("coverage");
    }
    if !g.oracles.is_empty() {
        parts.push("oracle");
    }
    if g.approval.is_some() {
        parts.push("approval");
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("[{}]", parts.join(" + "))
    }
}

/// Print gate status for a single step.
pub(super) fn print_gate_status(
    step: &PipelineStep,
    run: Option<&PipelineRun>,
    _definition: Option<&PipelineDefinition>,
    project_root: &Path,
) -> Result<()> {
    println!();
    println!("  {} Step: {}", "◆".cyan(), step.id.bold());

    let Some(ref gate) = step.gate else {
        println!(
            "    {} No gates configured for step '{}'.",
            "•".dimmed(),
            step.id
        );
        println!();
        return Ok(());
    };

    let live = run.is_some();
    let step_artifacts = if live {
        let r = run.unwrap();
        find_step_artifacts(project_root, &r.run_id, &step.id)
    } else {
        Vec::new()
    };

    if let Some(ref sg) = gate.structural {
        print_structural_gate(sg, live, &step_artifacts);
    }
    if let Some(pg) = &gate.procedural
        && (pg.require_review || pg.requires_distinct_tester())
    {
        print_procedural_gate(pg, live, &step_artifacts);
    }
    if let Some(ref cg) = gate.coverage
        && cg.require_input_manifest
    {
        println!("    {} Coverage: require input manifest", "•".dimmed(),);
    }
    print_oracle_gates(&gate.oracles);
    if let Some(ref ag) = gate.approval
        && ag.required
    {
        print_approval_gate(ag, run, &step.id);
    }

    println!();
    Ok(())
}

/// ✓ when live and satisfied, ✗ when live and unsatisfied, • when dry.
fn pass_icon(passed: bool, live: bool) -> String {
    match (live, passed) {
        (true, true) => "✓".green().to_string(),
        (true, false) => "✗".red().to_string(),
        (false, _) => "•".dimmed().to_string(),
    }
}

fn print_structural_gate(sg: &StructuralGate, live: bool, step_artifacts: &[ArtifactInfo]) {
    let type_desc = if sg.types.is_empty() {
        "any".to_string()
    } else {
        sg.types.join("/")
    };
    let matching: Vec<_> = if sg.types.is_empty() {
        step_artifacts.to_vec()
    } else {
        step_artifacts
            .iter()
            .filter(|a| sg.types.contains(&a.artifact_type))
            .cloned()
            .collect()
    };
    let icon = pass_icon(matching.len() >= sg.min_artifacts, live);
    let found = if live {
        format!(" — found {}", matching.len())
    } else {
        String::new()
    };
    println!(
        "    {} Structural: min {} {} artifact(s){}",
        icon, sg.min_artifacts, type_desc, found
    );
}

fn print_procedural_gate(pg: &ProceduralGate, live: bool, step_artifacts: &[ArtifactInfo]) {
    let type_desc = if pg.review_types.is_empty() {
        "all (except review)".to_string()
    } else {
        pg.review_types.join("/")
    };
    if live && pg.require_review {
        let reviews: Vec<_> = step_artifacts
            .iter()
            .filter(|a| a.artifact_type == "review")
            .collect();
        let missing: Vec<_> = step_artifacts
            .iter()
            .filter(|a| {
                if a.artifact_type == "review" {
                    return false;
                }
                if !pg.review_types.is_empty() && !pg.review_types.contains(&a.artifact_type) {
                    return false;
                }
                !reviews
                    .iter()
                    .any(|r| r.reviews_target.as_deref() == Some(&a.filename))
            })
            .collect();
        let icon = pass_icon(missing.is_empty(), live);
        println!(
            "    {} Procedural: require review for {} types — {} unreviewed",
            icon,
            type_desc,
            missing.len()
        );
    } else if pg.require_review {
        println!(
            "    {} Procedural: require review for {} types",
            "•".dimmed(),
            type_desc
        );
    }
    if let Some(mc) = pg.max_critical {
        println!("      {} max_critical: {}", "•".dimmed(), mc);
    }
    if let Some(mh) = pg.max_high {
        println!("      {} max_high: {}", "•".dimmed(), mh);
    }
    if pg.requires_distinct_tester() {
        println!(
            "      {} require_distinct_tester: true (editor≠tester, wai-2how)",
            "•".dimmed()
        );
    }
}

fn print_oracle_gates(oracles: &[OracleGate]) {
    for oracle in oracles {
        let scope = oracle.scope.as_deref().unwrap_or("artifact");
        let desc = oracle.description.as_deref().unwrap_or("");
        if !desc.is_empty() {
            println!(
                "    {} Oracle: {} — {} (scope: {})",
                "•".dimmed(),
                oracle.name,
                desc,
                scope
            );
        } else {
            println!(
                "    {} Oracle: {} (scope: {})",
                "•".dimmed(),
                oracle.name,
                scope
            );
        }
    }
}

fn print_approval_gate(ag: &ApprovalGate, run: Option<&PipelineRun>, step_id: &str) {
    let msg = ag.message.as_deref().unwrap_or("required");
    if let Some(r) = run {
        let icon = pass_icon(r.approvals.contains_key(step_id), true);
        let state = if r.approvals.contains_key(step_id) {
            "approved"
        } else {
            "pending"
        };
        println!("    {} Approval: {} ({})", icon, msg, state);
    } else {
        println!("    {} Approval: {}", "•".dimmed(), msg);
    }
}
