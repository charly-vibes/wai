//! Pipeline orchestration: start, advance, status, GC, wait, spawn, and the
//! second-reviewer risk/overlap analysis (EGRP G6).

mod advance;
mod current;
mod escalate;
mod gc;
mod overlap;
mod risk;
mod spawn;
mod start;
mod wait;

#[cfg(test)]
mod tests_escalate;

pub(crate) use advance::{cmd_approve, cmd_bypass, cmd_lock, cmd_next, record_handoff_artifact};
pub(crate) use current::{
    clear_complete_pipeline_run, pipeline_current_status, resolve_active_run_id, run_is_incomplete,
};
pub(crate) use escalate::{BdCli, BdRunner, Escalation, Filing, escalate};
pub(crate) use gc::cmd_gc;
pub(crate) use gc::{find_stale_runs, stale_threshold_days};
pub(crate) use overlap::overlap;
pub(crate) use risk::{HighRisk, changed_paths, is_high_risk};
pub(crate) use spawn::{SpawnRequest, cmd_spawn, cmd_spawn_resume, cmd_spawn_status};
pub(crate) use start::cmd_start;
pub(crate) use wait::{cmd_preflight, cmd_wait};
