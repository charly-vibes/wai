//! Purpose: spawned-lane gate (wai-2how editor≠tester; wai-vqd8.13
//! run-tied review spawn, EGRP G6).
//! Responsibilities: verify from run-tied spawn checkpoints that the
//! required lane actually ran in a distinct spawned session tied to this
//! run and step — for the test lane, session + brief isolation from every
//! `--lane edit` checkpoint; for other lanes (review), that every target
//! artifact of the step carries `produced_by:` equal to such a checkpoint's
//! session, plus the checkpoint-sourced reviewer_model in the pass message.
//! Rationale: declarative gates evaluate stored artifact state only; lane
//! separation is execution provenance, observable because `wai pipeline
//! spawn` stamps lane/run/step/model into each checkpoint and stores the
//! brief verbatim. Proven honestly: fresh-process spawn + artifact binding;
//! brief-content isolation is only checkable against recorded edit-lane
//! briefs.

use super::gates::{ArtifactInfo, find_step_artifacts};
use crate::pipeline_spawn::SpawnCheckpoint;
use std::fs;
use std::path::Path;

use super::{PipelineRun, PipelineStep};

/// Which lane a step requires, and what must be bound to it. `test` keeps
/// the historical distinct-tester checks (session + brief isolation vs the
/// edit lane); any other lane additionally requires every artifact of
/// `bind_artifact_kind` on the step to be `produced_by:` a lane checkpoint
/// session of this run + step.
pub(super) struct LaneSpec<'a> {
    /// Lane label stamped via `--lane` at spawn time.
    pub(super) lane: &'a str,
    /// Artifact kind bound to the lane (`None` = isolation-check mode).
    pub(super) bind_artifact_kind: Option<&'a str>,
}

/// Lane gate failures for `spec` (empty = pass):
///   1. a checkpoint tied to this run and step, stamped `--lane <lane>`,
///      exists;
///   2. tester lane: its session differs from every `--lane edit` session
///      of the run, and its brief does NOT embed any editor brief verbatim;
///   3. other lanes: every artifact of the bound kind on the step carries
///      `produced_by:` equal to one of the lane checkpoints' sessions.
///
/// Lane-less checkpoints tied to this run cannot prove lane separation and
/// are rejected with re-spawn guidance. Checkpoints from other runs or steps
/// are ignored (scoped evidence, not global).
pub(super) fn spawned_lane_failures(
    step: &PipelineStep,
    run: &PipelineRun,
    project_root: &Path,
    spec: &LaneSpec<'_>,
) -> Vec<String> {
    let tied = run_tied_checkpoints(project_root, &run.run_id);
    let mut failures = laneless_failures(&tied);
    let lane_cps = lane_cps_for_step(&tied, spec.lane, &step.id);
    if lane_cps.is_empty() {
        failures.push(no_spawn_failure(&step.id, &tied, spec.lane));
        return failures;
    }
    match spec.bind_artifact_kind {
        None => {
            let editors = lanes(&tied, "edit");
            for tester in &lane_cps {
                failures.extend(session_failures(tester, &editors));
                failures.extend(brief_failures(tester, &editors));
            }
        }
        Some(kind) => {
            let artifacts = find_step_artifacts(project_root, &run.run_id, &step.id);
            failures.extend(produced_by_failures(kind, spec.lane, &lane_cps, &artifacts));
            if failures.is_empty() {
                print_lane_pass(spec.lane, &step.id, &lane_cps);
            }
        }
    }
    failures
}

/// Failure for a step with no `<lane>` checkpoint bound to it. The test-lane
/// wording is kept byte-identical (wai-2how); when a `<lane>` checkpoint IS
/// tied to the run but carries no step stamp (the run definition was
/// unreadable at spawn time), the message names that gap instead of sending
/// the operator chasing a spawn that actually ran (wai-ygn2, EDGE-001).
fn no_spawn_failure(step_id: &str, tied: &[(String, SpawnCheckpoint)], lane: &str) -> String {
    let unstamped = tied
        .iter()
        .any(|(_, cp)| cp.tie.lane.as_deref() == Some(lane) && cp.tie.step_id.is_none());
    match (lane, unstamped) {
        ("test", false) => format!(
            "step '{step_id}': no distinct tester spawn for this step — run the test pass \
             via `wai pipeline spawn <name> \"<diff path + test command>\" --lane test` \
             before advancing"
        ),
        ("test", true) => format!(
            "step '{step_id}': a --lane test checkpoint exists but carries no step stamp \
             (the run definition was unreadable at spawn time) — re-spawn the tester \
             while this step is current"
        ),
        (_, false) => format!(
            "step '{step_id}': no {lane}-lane spawn for this step — spawn it via \
             `wai pipeline spawn <name> \"<{lane} brief>\" --lane {lane}` before advancing"
        ),
        (_, true) => format!(
            "step '{step_id}': a --lane {lane} checkpoint exists but carries no step stamp \
             (the run definition was unreadable at spawn time) — re-spawn the {lane} pass \
             while this step is current"
        ),
    }
}

/// Checkpoints tied to `run_id` (spawn name → checkpoint). Corrupt or
/// unreadable checkpoints are skipped — a corrupt file must not crash the
/// gate, and cannot prove a lane either way.
pub(super) fn run_tied_checkpoints(
    project_root: &Path,
    run_id: &str,
) -> Vec<(String, SpawnCheckpoint)> {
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

fn lane_cps_for_step<'a>(
    tied: &'a [(String, SpawnCheckpoint)],
    lane: &str,
    step_id: &str,
) -> Vec<&'a SpawnCheckpoint> {
    tied.iter()
        .filter(|(_, cp)| {
            cp.tie.lane.as_deref() == Some(lane) && cp.tie.step_id.as_deref() == Some(step_id)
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

/// wai-vqd8.13: every artifact of `kind` on the step must name a
/// `--lane <lane>` checkpoint of this run + step as its producer — otherwise
/// any session could have written the artifact next to a decoy spawn.
fn produced_by_failures(
    kind: &str,
    lane: &str,
    lane_cps: &[&SpawnCheckpoint],
    artifacts: &[ArtifactInfo],
) -> Vec<String> {
    artifacts
        .iter()
        .filter(|a| a.artifact_type == kind)
        .filter(|a| {
            !lane_cps
                .iter()
                .any(|cp| Some(cp.session.as_str()) == a.produced_by.as_deref())
        })
        .map(|a| {
            format!(
                "{kind} artifact '{}' must carry `produced_by:` equal to the session of a \
                 `--lane {lane}` spawn checkpoint tied to this run and step (found: {})",
                a.filename,
                a.produced_by.as_deref().unwrap_or("none")
            )
        })
        .collect()
}

/// Gate pass message for a bound lane: reviewer_model comes from the matched
/// checkpoint (`tie.model`, never review text); independence is derived by
/// the gate (context; a model-family check arrives with wai-vqd8.5).
fn print_lane_pass(lane: &str, step_id: &str, lane_cps: &[&SpawnCheckpoint]) {
    let model = lane_cps
        .iter()
        .find_map(|cp| cp.tie.model.as_deref())
        .unwrap_or("default");
    println!(
        "    spawned-lane gate: --lane {lane} verified for step '{step_id}'; \
         reviewer_model={model}, independence=context"
    );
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
