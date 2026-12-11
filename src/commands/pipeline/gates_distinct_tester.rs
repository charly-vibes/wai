//! Distinct-tester lane gate (wai-2how, editor≠tester).
//!
//! Purpose: verify from run-tied spawn checkpoints that the test pass ran in
//! a distinct spawned lane, not the editor's context. Responsibilities:
//! collect checkpoints tied to the run, require a `--lane test` checkpoint
//! for the step, and prove session + brief isolation from every `--lane
//! edit` checkpoint. Rationale: declarative gates evaluate stored artifact
//! state only; lane separation is execution provenance, observable because
//! `wai pipeline spawn` stamps lane/run/step into each checkpoint and stores
//! the brief verbatim.

use crate::pipeline_spawn::SpawnCheckpoint;
use std::fs;
use std::path::Path;

use super::{PipelineRun, PipelineStep};

/// Gate failures for the distinct-tester lane (empty = pass):
///   1. a checkpoint tied to this run and step, stamped `--lane test`,
///      exists (the tester actually ran in a distinct session);
///   2. its session differs from every `--lane edit` session of the run
///      (a shared session is the editor itself);
///   3. its brief does NOT embed any editor lane's brief verbatim (the
///      tester receives the written diff + test command, not the editor's
///      reasoning — checkpoints store the prompt verbatim, so this is a
///      deterministic substring check).
///
/// Lane-less checkpoints tied to this run cannot prove lane separation and
/// are rejected with re-spawn guidance. Checkpoints from other runs or steps
/// are ignored (scoped evidence, not global).
pub(super) fn distinct_tester_failures(
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
) -> Vec<String> {
    let tied = run_tied_checkpoints(project_root, &run.run_id);
    let mut failures = laneless_failures(&tied);
    let testers = testers_for_step(&tied, &step.id);
    if testers.is_empty() {
        failures.push(no_tester_failure(&step.id, &tied));
        return failures;
    }
    let editors = lanes(&tied, "edit");
    for tester in &testers {
        failures.extend(session_failures(tester, &editors));
        failures.extend(brief_failures(tester, &editors));
    }
    failures
}

/// Failure for a step with no tester checkpoint bound to it. When a
/// lane=test checkpoint IS tied to the run but carries no step stamp (the
/// run definition was unreadable at spawn time), the message names that gap
/// instead of sending the operator chasing a tester that actually ran
/// (wai-ygn2, EDGE-001).
fn no_tester_failure(step_id: &str, tied: &[(String, SpawnCheckpoint)]) -> String {
    if tied
        .iter()
        .any(|(_, cp)| cp.tie.lane.as_deref() == Some("test") && cp.tie.step_id.is_none())
    {
        format!(
            "step '{step_id}': a --lane test checkpoint exists but carries no step stamp \
             (the run definition was unreadable at spawn time) — re-spawn the tester \
             while this step is current"
        )
    } else {
        format!(
            "step '{step_id}': no distinct tester spawn for this step — run the test pass \
             via `wai pipeline spawn <name> \"<diff path + test command>\" --lane test` \
             before advancing"
        )
    }
}

/// Checkpoints tied to `run_id` (spawn name → checkpoint). Corrupt or
/// unreadable checkpoints are skipped — a corrupt file must not crash the
/// gate, and cannot prove a lane either way.
fn run_tied_checkpoints(project_root: &Path, run_id: &str) -> Vec<(String, SpawnCheckpoint)> {
    let spawns_dir = crate::config::wai_dir(project_root)
        .join("pipeline-runs")
        .join("spawns");
    let mut tied = Vec::new();
    if let Ok(entries) = fs::read_dir(&spawns_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(cp) = SpawnCheckpoint::load(&path) else {
                continue;
            };
            if cp.tie.run_id.as_deref() == Some(run_id) {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("?")
                    .to_string();
                tied.push((name, cp));
            }
        }
    }
    tied
}

/// Failures for lane-less checkpoints tied to this run: they cannot prove
/// who produced a pass, so the gate demands a re-spawn with `--lane`.
fn laneless_failures(tied: &[(String, SpawnCheckpoint)]) -> Vec<String> {
    tied.iter()
        .filter(|(_, cp)| cp.tie.lane.is_none())
        .map(|(name, _)| {
            format!(
                "spawn '{name}' lacks a lane stamp — re-spawn with \
                 `--lane <edit|test>` (a lane-less checkpoint cannot prove \
                 editor≠tester)"
            )
        })
        .collect()
}

fn testers_for_step<'a>(
    tied: &'a [(String, SpawnCheckpoint)],
    step_id: &str,
) -> Vec<&'a SpawnCheckpoint> {
    tied.iter()
        .filter(|(_, cp)| {
            cp.tie.lane.as_deref() == Some("test") && cp.tie.step_id.as_deref() == Some(step_id)
        })
        .map(|(_, cp)| cp)
        .collect()
}

fn lanes<'a>(tied: &'a [(String, SpawnCheckpoint)], lane: &str) -> Vec<&'a SpawnCheckpoint> {
    tied.iter()
        .filter(|(_, cp)| cp.tie.lane.as_deref() == Some(lane))
        .map(|(_, cp)| cp)
        .collect()
}

/// A tester reusing an editor session is the editor itself.
fn session_failures(tester: &SpawnCheckpoint, editors: &[&SpawnCheckpoint]) -> Vec<String> {
    if editors.iter().any(|e| e.session == tester.session) {
        vec![format!(
            "tester session '{}' is the same session as an editor lane — \
             editor≠tester violated",
            tester.session
        )]
    } else {
        Vec::new()
    }
}

/// A tester brief embedding an editor's brief carries the editor's context.
fn brief_failures(tester: &SpawnCheckpoint, editors: &[&SpawnCheckpoint]) -> Vec<String> {
    editors
        .iter()
        .filter(|e| !e.prompt.is_empty() && tester.prompt.contains(&e.prompt))
        .map(|e| {
            format!(
                "tester brief for session '{}' embeds editor context from session '{}' \
                 — the tester must receive only the written diff and the test command",
                tester.session, e.session
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline_spawn::SpawnTie;

    #[test]
    fn laneless_failures_names_each_laneless_spawn() {
        let tied = vec![
            (
                "a".to_string(),
                SpawnCheckpoint {
                    session: "a".to_string(),
                    pid: 1,
                    log_path: String::new(),
                    prompt: String::new(),
                    budget_minutes: 1,
                    started_at: String::new(),
                    tie: SpawnTie {
                        lane: None,
                        run_id: None,
                        step_id: None,
                        model: None,
                    },
                },
            ),
            (
                "b".to_string(),
                SpawnCheckpoint {
                    session: "b".to_string(),
                    pid: 2,
                    log_path: String::new(),
                    prompt: String::new(),
                    budget_minutes: 1,
                    started_at: String::new(),
                    tie: SpawnTie {
                        lane: Some("test".to_string()),
                        run_id: None,
                        step_id: None,
                        model: None,
                    },
                },
            ),
        ];
        let failures = laneless_failures(&tied);
        assert_eq!(failures.len(), 1);
        assert!(failures[0].contains("spawn 'a'"));
    }

    #[test]
    fn brief_failures_ignores_empty_editor_prompt() {
        let tester = SpawnCheckpoint {
            session: "t".to_string(),
            pid: 1,
            log_path: String::new(),
            prompt: "editor".to_string(),
            budget_minutes: 1,
            started_at: String::new(),
            tie: SpawnTie {
                lane: Some("test".to_string()),
                run_id: None,
                step_id: None,
                model: None,
            },
        };
        let editor = SpawnCheckpoint {
            session: "e".to_string(),
            pid: 2,
            log_path: String::new(),
            prompt: String::new(),
            budget_minutes: 1,
            started_at: String::new(),
            tie: SpawnTie {
                lane: Some("edit".to_string()),
                run_id: None,
                step_id: None,
                model: None,
            },
        };
        assert!(brief_failures(&tester, &[&editor]).is_empty());
    }

    #[test]
    fn session_failures_flags_shared_session() {
        let tester = SpawnCheckpoint {
            session: "shared".to_string(),
            pid: 1,
            log_path: String::new(),
            prompt: String::new(),
            budget_minutes: 1,
            started_at: String::new(),
            tie: SpawnTie {
                lane: Some("test".to_string()),
                run_id: None,
                step_id: None,
                model: None,
            },
        };
        let editor = SpawnCheckpoint {
            session: "shared".to_string(),
            pid: 2,
            log_path: String::new(),
            prompt: String::new(),
            budget_minutes: 1,
            started_at: String::new(),
            tie: SpawnTie {
                lane: Some("edit".to_string()),
                run_id: None,
                step_id: None,
                model: None,
            },
        };
        assert_eq!(session_failures(&tester, &[&editor]).len(), 1);
    }
}
