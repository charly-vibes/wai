// Library interface for the `wai pipeline spawn` wrapper (ticket wai-tdnv,
// openspec change add-orchestrator-spawn-wrapper).
//! Purpose: pure spawn-checkpoint logic for the canonical subagent spawn
//! wrapper — checkpoint records, liveness classification, and one-line status
//! formatting. Responsibilities: serialize/deserialize the checkpoint file
//! that makes every spawn resumable and discoverable (canon Invariant 2),
//! classify a spawn as running/exited/budget-exhausted from pid liveness plus
//! a log-tail probe (canon Invariant 7: progress must be pokeable), and format
//! exactly one status line per spawn. Rationale: October 2026 measured 178
//! blocking `pi -p` orchestration calls (~48h) with several wedged until
//! 3600–7200s bash timeouts because spawn safety was prose, not tooling; the
//! wrapper encodes canon Invariants 2/6/7/8 as a capability. Declared in both
//! the lib and the bin (pattern: `pipeline_wait`, `matrix`, `plugin`) so
//! integration tests reach it via `wai::pipeline_spawn` while the process
//! supervision (`cmd_spawn`, `cmd_spawn_status`, `cmd_spawn_resume`) stays
//! bin-side in `src/commands/pipeline/orchestration.rs`.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// The checkpoint record written at spawn time. This file IS the
/// resume/discoverability record: session name, supervisor pid, log path,
/// prompt, wall-clock budget, and start timestamp.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpawnCheckpoint {
    /// pi session name (the `-n` value; the spawn name verbatim).
    pub session: String,
    /// pid of the supervising `timeout` process that wraps the spawn.
    pub pid: u32,
    /// Absolute path of the log file the spawn streams into.
    pub log_path: String,
    /// The prompt/brief text handed to the subagent (verbatim — resume must
    /// be able to prove the brief was NOT re-prompted).
    pub prompt: String,
    /// Wall-clock budget in minutes enforced by the `timeout` wrapper.
    pub budget_minutes: u64,
    /// Spawn start time, RFC3339 (Utc).
    pub started_at: String,
    /// Spawn-start "tie" stamps (lane, run, step, model) — serialized
    /// flattened, so the JSON keys stay top-level and legacy flat
    /// checkpoints (with or without them) load unchanged (wai-vqd8.27).
    #[serde(flatten)]
    pub tie: SpawnTie,
}

/// The run-tie stamps of a spawn checkpoint, grouped to keep
/// `SpawnCheckpoint`'s top-level field count within budget. Each stamp is
/// optional: legacy checkpoints spawned before stamping load with `None`,
/// and such checkpoints cannot prove lane separation, so gates like
/// `require_distinct_tester` reject them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpawnTie {
    /// Lane label (e.g. "edit", "test", "review") recorded via `--lane`
    /// (wai-2how).
    #[serde(default)]
    pub lane: Option<String>,
    /// Active pipeline run id at spawn time (auto-stamped; wai-2how).
    #[serde(default)]
    pub run_id: Option<String>,
    /// Id of the pipeline step that was current at spawn time
    /// (auto-stamped; wai-2how).
    #[serde(default)]
    pub step_id: Option<String>,
    /// Model pattern passed to the pi backend via `--model` (wai-vqd8.27).
    /// `None` = backend default (never guessed); legacy checkpoints without
    /// the field load as `None`.
    #[serde(default)]
    pub model: Option<String>,
}

impl SpawnCheckpoint {
    /// Write the checkpoint as pretty JSON. The parent creates the directory.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, json)
    }

    /// Load a checkpoint written by `save`.
    pub fn load(path: &Path) -> std::io::Result<SpawnCheckpoint> {
        let json = std::fs::read_to_string(path)?;
        serde_json::from_str(&json)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

/// Build the backend argv for a fresh spawn: `pi -p -n <name> [--model <pattern>] <prompt>`
/// (wai-vqd8.27). `model == None` never injects a model string — the backend
/// default applies; the pattern is passed verbatim.
pub fn pi_spawn_argv(session: &str, prompt: &str, model: Option<&str>) -> Vec<String> {
    let mut args = vec![
        "pi".to_string(),
        "-p".to_string(),
        "-n".to_string(),
        session.to_string(),
    ];
    if let Some(m) = model {
        args.push("--model".to_string());
        args.push(m.to_string());
    }
    args.push(prompt.to_string());
    args
}

/// Build the backend argv for a resume: `pi -c -p -n <name> [--model <pattern>] [followup]`
/// (wai-vqd8.27). The model is inherited from the parent checkpoint.
pub fn pi_resume_argv(session: &str, followup: Option<&str>, model: Option<&str>) -> Vec<String> {
    let mut args = vec![
        "pi".to_string(),
        "-c".to_string(),
        "-p".to_string(),
        "-n".to_string(),
        session.to_string(),
    ];
    if let Some(m) = model {
        args.push("--model".to_string());
        args.push(m.to_string());
    }
    if let Some(f) = followup {
        args.push(f.to_string());
    }
    args
}

/// Classified state of a checkpointed spawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpawnStatus {
    /// Supervisor pid alive and within the wall-clock budget.
    Running,
    /// Supervisor pid is gone — the spawn terminated (normally, errored, or
    /// was budget-killed). The log tail's last non-empty line is the probe.
    Exited { last_line: String },
    /// Pid alive but the wall-clock budget has elapsed — the `timeout`
    /// wrapper should kill it imminently; report the overrun so the
    /// orchestrator knows the spawn is wedged, not healthy.
    BudgetExhausted { budget_minutes: u64 },
}

/// Classify a spawn from its inputs. Precedence: a dead pid ALWAYS means
/// Exited (terminal beats a stale deadline — the budget kill also ends the
/// pid); an alive pid past its deadline is BudgetExhausted; anything else is
/// Running. An unparseable `started_at` degrades to Running (defensive: a
/// corrupt timestamp must never misreport a live spawn as wedged).
pub fn classify(
    pid_alive: bool,
    budget_minutes: u64,
    started_at_rfc3339: &str,
    now: chrono::DateTime<chrono::Utc>,
    log_tail: &str,
) -> SpawnStatus {
    if !pid_alive {
        return SpawnStatus::Exited {
            last_line: last_nonempty_line(log_tail).to_string(),
        };
    }
    if let Some(started) = chrono::DateTime::parse_from_rfc3339(started_at_rfc3339)
        .ok()
        .map(|d| d.with_timezone(&chrono::Utc))
        && now - started >= chrono::Duration::minutes(budget_minutes.max(1) as i64)
    {
        return SpawnStatus::BudgetExhausted { budget_minutes };
    }
    SpawnStatus::Running
}

/// The last non-empty line of the log tail (the one-line probe evidence for
/// an exited spawn). Empty output degrades to a marker, never an empty string.
pub fn last_nonempty_line(tail: &str) -> &str {
    tail.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("no output yet")
}

/// Format the ONE status line for a spawn. Every branch names the spawn and
/// the log path (canon Invariant 7: one command answers what is running,
/// done or stuck, where is the log). Never multi-line.
pub fn status_line(checkpoint: &SpawnCheckpoint, status: &SpawnStatus) -> String {
    let name = &checkpoint.session;
    let log = &checkpoint.log_path;
    match status {
        SpawnStatus::Running => {
            format!(
                "{name}: running — log {log} (budget {}m)",
                checkpoint.budget_minutes
            )
        }
        SpawnStatus::Exited { last_line } => {
            format!("{name}: exited — log {log} — last output: {last_line}")
        }
        SpawnStatus::BudgetExhausted { budget_minutes } => {
            format!("{name}: BUDGET EXHAUSTED ({budget_minutes}m) — log {log}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // wai-vqd8.27 test 1a: --model reaches the backend argv when set.
    #[test]
    fn spawn_argv_includes_model_when_set() {
        let args = pi_spawn_argv("sess", "the prompt", Some("anthropic/claude-opus-4"));
        assert_eq!(
            args,
            vec![
                "pi",
                "-p",
                "-n",
                "sess",
                "--model",
                "anthropic/claude-opus-4",
                "the prompt",
            ]
        );
    }

    // wai-vqd8.27 test 1b: argv unchanged (no --model) when None.
    #[test]
    fn spawn_argv_omits_model_when_none() {
        let args = pi_spawn_argv("sess", "the prompt", None);
        assert_eq!(args, vec!["pi", "-p", "-n", "sess", "the prompt"]);
    }

    // wai-vqd8.27 test 1c: resume argv also carries --model when set.
    #[test]
    fn resume_argv_includes_model_when_set() {
        let args = pi_resume_argv("sess-resume", Some("followup"), Some("zai/glm"));
        assert_eq!(
            args,
            vec![
                "pi",
                "-c",
                "-p",
                "-n",
                "sess-resume",
                "--model",
                "zai/glm",
                "followup",
            ]
        );
        let no_followup = pi_resume_argv("sess-resume", None, None);
        assert_eq!(no_followup, vec!["pi", "-c", "-p", "-n", "sess-resume"]);
    }

    // wai-vqd8.27 test 2: checkpoint with model round-trips through save/load.
    #[test]
    fn checkpoint_model_round_trips() {
        let dir = std::env::temp_dir().join(format!("wai-vqd827-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cp.json");
        let cp = SpawnCheckpoint {
            session: "sess".into(),
            pid: 42,
            log_path: "/tmp/sess.log".into(),
            prompt: "p".into(),
            budget_minutes: 5,
            started_at: "2026-12-11T00:00:00Z".into(),
            tie: SpawnTie {
                lane: Some("edit".into()),
                run_id: None,
                step_id: None,
                model: Some("anthropic/claude-opus-4".into()),
            },
        };
        cp.save(&path).unwrap();
        let loaded = SpawnCheckpoint::load(&path).unwrap();
        assert_eq!(loaded, cp);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // wai-vqd8.27 test 3: legacy checkpoint JSON without `model` loads as None.
    #[test]
    fn legacy_checkpoint_without_model_loads() {
        let legacy = r#"{
            "session": "sess",
            "pid": 7,
            "log_path": "/tmp/sess.log",
            "prompt": "p",
            "budget_minutes": 10,
            "started_at": "2026-12-11T00:00:00Z"
        }"#;
        let cp: SpawnCheckpoint = serde_json::from_str(legacy).unwrap();
        assert_eq!(
            cp.tie,
            SpawnTie {
                lane: None,
                run_id: None,
                step_id: None,
                model: None
            }
        );
    }
}
