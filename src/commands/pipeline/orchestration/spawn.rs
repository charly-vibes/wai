use miette::Result;
use std::path::Path;

/// Best-effort run tie for a spawn launched mid-run (wai-2how): resolves the
/// active run (env/pointer) and stamps its run id plus the current step id.
/// No active run degrades to `(None, None)`; an unreadable definition stamps
/// the run but leaves the step unstamped (`cmd_spawn` warns). The spawn
/// itself must never fail because of run bookkeeping.
fn active_run_tie(project_root: &std::path::Path) -> (Option<String>, Option<String>) {
    let Ok(run_id) = super::current::resolve_active_run_id(project_root) else {
        return (None, None);
    };
    let run_path = crate::config::wai_dir(project_root)
        .join("pipeline-runs")
        .join(format!("{run_id}.yml"));
    let Ok(text) = std::fs::read_to_string(&run_path) else {
        return (None, None);
    };
    let Ok(run) = serde_yml::from_str::<crate::commands::pipeline::PipelineRun>(&text) else {
        return (None, None);
    };
    let def_path =
        crate::config::pipelines_dir(project_root).join(format!("{}.toml", run.pipeline));
    let step_id = crate::commands::pipeline::definition::load_pipeline_toml(&def_path)
        .ok()
        .and_then(|d| d.steps.get(run.current_step).map(|s| s.id.clone()));
    (Some(run_id), step_id)
}

/// Active-run tie with an operator-facing warning when the step stamp
/// cannot be made (wai-ygn2, EDGE-001): gates on the current step will
/// reject the spawn, so say so at spawn time instead of at gate time.
fn run_tie_with_warning(project_root: &std::path::Path) -> (Option<String>, Option<String>) {
    let tie = active_run_tie(project_root);
    if tie.0.is_some() && tie.1.is_none() {
        println!(
            "⚠ run tied but step stamp failed — the pipeline definition was unreadable; \
             gates requiring lane separation for the current step will not accept \
             this spawn (re-spawn with the definition in place)"
        );
    }
    tie
}

// ─── spawn wrapper (ticket wai-tdnv) ─────────────────────────────────────────

/// Canonical directory for spawn checkpoints and logs, relative to the
/// workspace root. Created on demand by every spawn verb.
fn spawns_dir() -> Result<std::path::PathBuf> {
    let project_root = crate::commands::require_project()?;
    spawns_dir_at(&project_root)
}

/// Same as [`spawns_dir`], for a caller that already resolved the project
/// root (avoids a second `require_project` lookup in `cmd_spawn`).
fn spawns_dir_at(project_root: &std::path::Path) -> Result<std::path::PathBuf> {
    let dir = crate::config::wai_dir(project_root)
        .join("pipeline-runs")
        .join("spawns");
    std::fs::create_dir_all(&dir)
        .map_err(|e| miette::miette!("failed to create spawns dir {}: {e}", dir.display()))?;
    Ok(dir)
}

/// Refuse a spawn name that could escape the checkpoint/log paths (the name
/// IS the basename of both files). Canon: retries are NEW named sessions with
/// a `-retry` suffix, never the same name.
fn validate_spawn_name(name: &str) -> Result<()> {
    if name.trim().is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name == "."
        || name == ".."
    {
        return Err(miette::miette!(
            "invalid spawn name {name:?} — must be a non-empty filename-safe \
             session name (retries are new names with a -retry suffix)"
        ));
    }
    Ok(())
}

/// Launch `timeout <budget>s pi <args...>` DETACHED: stdout/stderr stream to
/// the log file, stdin nulled, and the child is NOT waited on — wai returns
/// immediately and the supervisor is reparented when wai exits. Returns the
/// supervisor pid for the checkpoint.
fn launch_detached(
    args: &[String],
    budget_minutes: u64,
    log_path: &std::path::Path,
) -> Result<u32> {
    // Both stdout AND stderr stream to the log file: a piped-but-never-drained
    // stderr fills the OS pipe buffer at ~64KB and blocks the spawn forever
    // while status still reports running — the capture-then-drain-after-wait
    // pipe-deadlock class caught by ro5u on the wait primitive (wai-63h9).
    let log_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(|e| miette::miette!("failed to open log {}: {e}", log_path.display()))?;
    let stderr_file = log_file
        .try_clone()
        .map_err(|e| miette::miette!("failed to dup log handle: {e}"))?;
    let child = std::process::Command::new("timeout")
        .arg(format!("{}s", budget_minutes.saturating_mul(60)))
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(log_file))
        .stderr(std::process::Stdio::from(stderr_file))
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                miette::miette!(
                    "`timeout` binary not found on PATH — the wall-clock budget \
                     (canon invariant 8: never blind-block) cannot be enforced; \
                     install coreutils or fix PATH"
                )
            } else {
                miette::miette!("failed to launch spawn: {e}")
            }
        })?;
    Ok(child.id())
}

/// Liveness probe for a supervisor pid. Linux (the supported platform):
/// `/proc/<pid>` existence — zero forks, zero external dependencies, precise.
/// Other platforms fall back to `kill -0` (needs procps/coreutils kill).
fn pid_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

/// Read the last chunk of a log file and return its text (the one-line probe
/// evidence source). Missing/empty logs degrade to "".
fn log_tail(log_path: &std::path::Path) -> String {
    use std::io::{Read, Seek};
    let Ok(mut f) = std::fs::File::open(log_path) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(4096);
    if f.seek(std::io::SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    // Read bytes, not a String: the seek boundary can split a multi-byte
    // UTF-8 char, and read_to_string would error (swallowed → empty probe).
    let mut bytes = Vec::new();
    let _ = f.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Request for a canonical spawn (wai-vqd8.27): everything `cmd_spawn` needs,
/// packed so the app function stays within the 4-param complexity budget.
#[derive(Debug, Clone)]
pub struct SpawnRequest {
    /// pi session name (also the checkpoint/log basename).
    pub name: String,
    /// Prompt/brief text handed to the subagent.
    pub prompt: String,
    /// Wall-clock budget in minutes.
    pub budget_minutes: u64,
    /// Lane label for the checkpoint (wai-2how).
    pub lane: Option<String>,
    /// Model pattern passed to pi via `--model`; None = backend default
    /// (never guessed) (wai-vqd8.27).
    pub model: Option<String>,
}

/// `wai pipeline spawn <name> <prompt> [--budget <minutes>] [--model <pattern>]`
/// — canonical spawn: detached `pi -p -n <name> [--model <pattern>] <prompt>`
/// under a wall-clock budget, streaming to the canonical log path, with a
/// checkpoint written before returning (the checkpoint is the
/// resume/discoverability record).
pub fn cmd_spawn(req: SpawnRequest) -> Result<()> {
    let SpawnRequest {
        name,
        prompt,
        budget_minutes,
        lane,
        model,
    } = req;
    validate_spawn_name(&name)?;
    if budget_minutes == 0 {
        return Err(miette::miette!(
            "--budget must be at least 1 minute — a zero budget would kill \
             the spawn instantly"
        ));
    }
    if lane.as_deref().is_some_and(|l| l.trim().is_empty()) {
        return Err(miette::miette!(
            "--lane must be a non-empty label (e.g. edit, test, review)"
        ));
    }
    let project_root = crate::commands::require_project()?;
    let dir = spawns_dir_at(&project_root)?;
    let checkpoint_path = dir.join(format!("{name}.json"));
    if checkpoint_path.exists() {
        return Err(miette::miette!(
            "spawn {name} is already checkpointed — probe it with \
             'wai pipeline spawn-status {name}' or use a new -retry name \
             (canon invariant 6: retries are new named sessions)"
        ));
    }
    let log_path = dir.join(format!("{name}.log"));
    let args = crate::pipeline_spawn::pi_spawn_argv(&name, &prompt, model.as_deref());
    let pid = launch_detached(&args, budget_minutes, &log_path)?;
    // Auto-stamp the active run (best effort, wai-2how): a spawn launched
    // mid-run is tied to that run and its current step so gates can verify
    // lane separation; run_tie_with_warning reports a failed step stamp.
    let (run_id, step_id) = run_tie_with_warning(&project_root);
    let checkpoint = crate::pipeline_spawn::SpawnCheckpoint {
        session: name.to_string(),
        pid,
        log_path: log_path.display().to_string(),
        prompt: prompt.to_string(),
        budget_minutes,
        started_at: chrono::Utc::now().to_rfc3339(),
        tie: crate::pipeline_spawn::SpawnTie {
            lane: lane.map(|l| l.to_string()),
            run_id,
            step_id,
            model,
        },
    };
    persist_spawn_checkpoint(&checkpoint_path, checkpoint)?;
    println!(
        "spawn {name}: launched (pid {pid}) — log {} — budget {budget_minutes}m",
        log_path.display()
    );
    println!("→ probe: wai pipeline spawn-status {name}");
    Ok(())
}

/// Persist a freshly launched spawn's checkpoint (wai-2how): the tie stamps
/// lane/run/step so gates can verify lane separation.
fn persist_spawn_checkpoint(
    checkpoint_path: &Path,
    checkpoint: crate::pipeline_spawn::SpawnCheckpoint,
) -> Result<()> {
    checkpoint
        .save(checkpoint_path)
        .map_err(|e| miette::miette!("failed to write checkpoint: {e}"))
}

/// `wai pipeline spawn-status [name]` — one line per checkpointed spawn:
/// running / exited / budget-exhausted + log path, classified from pid
/// liveness plus a log-tail probe. Never opens session JSONLs.
pub fn cmd_spawn_status(name: Option<&str>) -> Result<()> {
    let dir = spawns_dir()?;
    let mut paths: Vec<std::path::PathBuf> = match name {
        Some(n) => {
            validate_spawn_name(n)?;
            let p = dir.join(format!("{n}.json"));
            if !p.exists() {
                return Err(miette::miette!(
                    "no checkpoint for spawn {n} — nothing was spawned under \
                     that name in this workspace"
                ));
            }
            vec![p]
        }
        None => {
            let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
                .map_err(|e| miette::miette!("failed to read spawns dir: {e}"))?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect();
            found.sort();
            found
        }
    };
    paths.sort();
    if paths.is_empty() {
        println!("no spawns checkpointed in {}", dir.display());
        return Ok(());
    }
    let now = chrono::Utc::now();
    for path in &paths {
        let checkpoint = crate::pipeline_spawn::SpawnCheckpoint::load(path)
            .map_err(|e| miette::miette!("failed to read checkpoint {}: {e}", path.display()))?;
        let alive = pid_alive(checkpoint.pid);
        let status = crate::pipeline_spawn::classify(
            alive,
            checkpoint.budget_minutes,
            &checkpoint.started_at,
            now,
            &log_tail(std::path::Path::new(&checkpoint.log_path)),
        );
        println!(
            "{}",
            crate::pipeline_spawn::status_line(&checkpoint, &status)
        );
    }
    Ok(())
}

/// Pure construction of the resume checkpoint from its parent (wai-vqd8.27
/// refactor for testability): the resume proves it did NOT re-prompt by
/// recording the parent's prompt, and inherits the parent's budget, lane,
/// run tie, and model.
fn resume_checkpoint_from(
    parent: &crate::pipeline_spawn::SpawnCheckpoint,
    resume_session: &str,
    pid: u32,
    log_path: String,
) -> crate::pipeline_spawn::SpawnCheckpoint {
    crate::pipeline_spawn::SpawnCheckpoint {
        session: resume_session.to_string(),
        pid,
        log_path,
        // Record the PARENT's prompt: the resume did NOT re-prompt it, and
        // the checkpoint must be able to prove that.
        prompt: parent.prompt.clone(),
        budget_minutes: parent.budget_minutes,
        started_at: chrono::Utc::now().to_rfc3339(),
        // Resume continues the parent's lane, run tie, and model (wai-2how,
        // wai-vqd8.27).
        tie: parent.tie.clone(),
    }
}

/// `wai pipeline spawn-resume <name> [followup]` — canon invariant 6: an
/// interrupted-but-healthy spawn resumes via `pi -c -p -n "<name>-resume"`
/// against the existing named session, detached with a fresh checkpoint.
/// Never re-prompts the full brief. A wedged spawn is a new -retry session,
/// not a resume.
pub fn cmd_spawn_resume(name: &str, followup: Option<&str>) -> Result<()> {
    validate_spawn_name(name)?;
    let dir = spawns_dir()?;
    let checkpoint_path = dir.join(format!("{name}.json"));
    if !checkpoint_path.exists() {
        return Err(miette::miette!(
            "no checkpoint for spawn {name} — resume requires the checkpoint \
             record; if this is a wedged spawn, retry as a new named session \
             with a -retry suffix instead (canon invariant 6)"
        ));
    }
    let parent = crate::pipeline_spawn::SpawnCheckpoint::load(&checkpoint_path)
        .map_err(|e| miette::miette!("failed to read checkpoint: {e}"))?;
    let resume_session = format!("{name}-resume");
    let resume_checkpoint_path = dir.join(format!("{resume_session}.json"));
    if resume_checkpoint_path.exists() {
        return Err(miette::miette!(
            "spawn {resume_session} is already checkpointed — probe it with \
             'wai pipeline spawn-status {resume_session}'; a second resume \
             after another interruption needs manual triage"
        ));
    }
    let log_path = dir.join(format!("{resume_session}.log"));
    let args = crate::pipeline_spawn::pi_resume_argv(
        &resume_session,
        followup,
        parent.tie.model.as_deref(),
    );
    let pid = launch_detached(&args, parent.budget_minutes, &log_path)?;
    let checkpoint = resume_checkpoint_from(
        &parent,
        &resume_session,
        pid,
        log_path.display().to_string(),
    );
    checkpoint
        .save(&resume_checkpoint_path)
        .map_err(|e| miette::miette!("failed to write resume checkpoint: {e}"))?;
    let resumed = checkpoint.session;
    println!(
        "spawn {resumed}: resumed (pid {pid}) — log {} — budget {}m",
        log_path.display(),
        checkpoint.budget_minutes
    );
    println!("→ probe: wai pipeline spawn-status {resumed}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parent_checkpoint() -> crate::pipeline_spawn::SpawnCheckpoint {
        crate::pipeline_spawn::SpawnCheckpoint {
            session: "sess".into(),
            pid: 9,
            log_path: "/tmp/sess.log".into(),
            prompt: "brief".into(),
            budget_minutes: 15,
            started_at: "2026-12-11T00:00:00Z".into(),
            tie: crate::pipeline_spawn::SpawnTie {
                lane: Some("review".into()),
                run_id: Some("run-1".into()),
                step_id: Some("s2".into()),
                model: Some("zai/glm".into()),
            },
        }
    }

    // wai-vqd8.27 test 4: the resume checkpoint inherits the parent's model
    // (and the other inherited stamps) rather than re-prompting or guessing.
    #[test]
    fn resume_checkpoint_inherits_parent_model() {
        let parent = parent_checkpoint();
        let cp = resume_checkpoint_from(&parent, "sess-resume", 77, "/tmp/sr.log".into());
        assert_eq!(cp.tie.model.as_deref(), Some("zai/glm"));
        assert_eq!(cp.prompt, "brief");
        assert_eq!(cp.budget_minutes, 15);
        assert_eq!(cp.tie.lane.as_deref(), Some("review"));
        assert_eq!(cp.tie.run_id.as_deref(), Some("run-1"));
        assert_eq!(cp.session, "sess-resume");
        assert_eq!(cp.pid, 77);
    }

    // A parent without a model stays modelless on resume: None is backend
    // default, never guessed (wai-vqd8.27).
    #[test]
    fn resume_checkpoint_without_parent_model_stays_none() {
        let mut parent = parent_checkpoint();
        parent.tie.model = None;
        let cp = resume_checkpoint_from(&parent, "sess-resume", 77, "/tmp/sr.log".into());
        assert_eq!(cp.tie.model, None);
    }

    // SpawnRequest destructuring drives cmd_spawn's argv via pi_spawn_argv;
    // the request shape keeps cmd_spawn within the 4-param budget.
    #[test]
    fn spawn_request_model_reaches_argv() {
        let req = SpawnRequest {
            name: "sess".into(),
            prompt: "brief".into(),
            budget_minutes: 10,
            lane: None,
            model: Some("zai/glm".into()),
        };
        let args =
            crate::pipeline_spawn::pi_spawn_argv(&req.name, &req.prompt, req.model.as_deref());
        assert!(args.windows(2).any(|w| w == ["--model", "zai/glm"]));
    }
}
