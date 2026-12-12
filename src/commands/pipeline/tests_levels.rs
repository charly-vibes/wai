//! Purpose: unit tests for the autonomy level state, the pure transition
//! evaluator, and the monotone override (wai-vqd8.10 + wai-vqd8.18, EGRP
//! Q7/§L/G8).
//! Responsibilities: pin every named red gate from the tickets — promotion
//! thresholds (20 clean outcomes → L1; 50 below 3% → L2), demotion on a
//! rolling escape-rate breach and on each breaker (frozen-scenario escape,
//! main red > 24h) with at most one transition per evaluation, breaker
//! consumption (a consumed trigger never re-fires; a new trigger does), the
//! monotone `lower` CLI (equal/raise rejected naming the current level, a
//! valid lower recorded with its override and resumable promotion),
//! absent-state and stale-watcher fail-safe behavior, the filtered fold
//! that binds aggregates to the last transition, and pure-fn determinism.
//! Rationale: each ticket red gate maps to one table-driven scenario over
//! the pure `decide` (no I/O, deterministic timestamps), while state-file
//! and CLI behaviors run against temp projects through the real
//! save/load/append paths — the same fixture discipline as tests_metrics.

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use serde_json::json;
use tempfile::TempDir;

use crate::commands::pipeline::levels::{
    DemotionTrigger, LaneAggregates, LaneStatus, Level, LevelState, LowerRequest, MainHealthView,
    StatusReport, TransitionKind, Window, apply_transition, decide, health_view, implicit_state,
    last_transition, load_state, lower_in, save_state, status_report,
};
use crate::commands::pipeline::metrics::escapes::escape_fold_filtered;
use crate::commands::pipeline::metrics::store::{
    ChainLinks, EscapePayload, EscapedFrom, Event, EventKind, Payload, PendingEvent,
};
use crate::commands::pipeline::metrics::{EscapeFilter, EscapeReport};

/// A fresh project root for one test's state and store fixtures.
fn root() -> TempDir {
    tempfile::tempdir().unwrap()
}

/// The fixed evaluation instant every pure test decides at (2026-12-11 noon).
fn fixed_now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 11, 12, 0, 0).unwrap()
}

/// A state for wai/afk with explicit transition timestamps.
fn lane_state(level: Level, promoted: Option<&str>, demoted: Option<&str>) -> LevelState {
    LevelState {
        schema_version: 1,
        repo: "wai".to_string(),
        lane: "afk".to_string(),
        level,
        promoted_at: promoted.map(str::to_string),
        demoted_at: demoted.map(str::to_string),
        reason: None,
        override_record: None,
    }
}

/// Aggregates as (observations, escapes) windows plus a frozen-escape count,
/// already bound to the state's last transition the way lane_figures does.
fn agg(since: (usize, usize), rolling: (usize, usize), frozen: usize) -> LaneAggregates {
    LaneAggregates {
        since: Window {
            observations: since.0,
            escapes: since.1,
        },
        rolling: Window {
            observations: rolling.0,
            escapes: rolling.1,
        },
        frozen_since: frozen,
    }
}

/// A main-health view with one observation (or an empty/absent record).
fn health(red_since: Option<&str>, newest: Option<&str>) -> MainHealthView {
    MainHealthView {
        observations: usize::from(newest.is_some()),
        red_since: red_since.map(str::to_string),
        newest: newest.map(str::to_string),
    }
}

/// One synthetic stored event for the pure fold-filter tests.
fn event(ts: &str, repo: Option<&str>, lane: Option<&str>, frozen: Option<bool>) -> Event {
    Event {
        seq: 0,
        ts: ts.to_string(),
        writer: "tests::levels".to_string(),
        run_id: None,
        repo: repo.map(str::to_string),
        lane: lane.map(str::to_string),
        kind: EventKind::EscapeRecorded,
        payload: json!({
            "ticket": "wai-t1",
            "escaped_from": "none",
            "found_by": null,
            "frozen_scenario": frozen,
            "export_sha256": "deadbeef",
        }),
        chain: ChainLinks {
            prev_sha256: String::new(),
            sha256: String::new(),
        },
    }
}

/// Append one clean closed-ticket outcome through the typed chokepoint.
fn append_outcome(dir: &TempDir, repo: &str, lane: &str) {
    store_append(
        dir,
        PendingEvent {
            writer: "tests::levels".to_string(),
            run_id: None,
            repo: Some(repo.to_string()),
            lane: Some(lane.to_string()),
            payload: Payload::EscapeRecorded(EscapePayload {
                ticket: format!("{repo}-{lane}-ticket"),
                escaped_from: EscapedFrom::None,
                found_by: None,
                frozen_scenario: None,
                export_sha256: Some("deadbeef".to_string()),
            }),
        },
    );
}

fn store_append(dir: &TempDir, event: PendingEvent) {
    crate::commands::pipeline::metrics::store::append(dir.path(), event).unwrap();
}

fn lane_row<'a>(report: &'a StatusReport, repo: &str, lane: &str) -> &'a LaneStatus {
    report
        .lanes
        .iter()
        .find(|row| row.repo == repo && row.lane == lane)
        .unwrap_or_else(|| panic!("no status row for {repo}/{lane}"))
}

fn row_of(report: &EscapeReport, repo: &str, lane: &str) -> (usize, usize) {
    report
        .per_repo_lane
        .iter()
        .find(|key| key.repo == repo && key.lane == lane)
        .map(|key| (key.observations, key.escapes))
        .unwrap_or((0, 0))
}

/// L0→L1 at ≥ 20 outcomes with 0 escapes; 19 outcomes or one escape → none.
#[test]
fn level_promotes_after_20_clean_tickets() {
    let now = fixed_now();
    let state = lane_state(Level::L0, None, None);
    let promoted = decide(now, &state, &agg((20, 0), (20, 0), 0), &health(None, None)).unwrap();
    assert_eq!(promoted.kind, TransitionKind::Promote);
    assert_eq!(promoted.to, Level::L1);
    assert!(promoted.reason.contains("20 outcomes"));
    assert!(promoted.reason.contains("0 escapes"));
    assert!(decide(now, &state, &agg((19, 0), (19, 0), 0), &health(None, None)).is_none());
    assert!(decide(now, &state, &agg((20, 1), (20, 1), 0), &health(None, None)).is_none());
}

/// L1→L2 at ≥ 50 outcomes with rate < 3%: 1/50 = 2% promotes, 49 outcomes
/// and a ≥ 3% window do not; at 4% the protective demotion wins.
#[test]
fn level_promotes_to_l2_after_50_tickets_below_3pct() {
    let now = fixed_now();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    let promoted = decide(now, &state, &agg((50, 1), (50, 1), 0), &health(None, None)).unwrap();
    assert_eq!(promoted.to, Level::L2);
    assert!(promoted.reason.contains("2.0%"));
    assert!(decide(now, &state, &agg((49, 0), (49, 0), 0), &health(None, None)).is_none());
    assert!(decide(now, &state, &agg((60, 2), (50, 1), 0), &health(None, None)).is_none());
    let demoted = decide(now, &state, &agg((50, 2), (50, 2), 0), &health(None, None)).unwrap();
    assert_eq!(
        demoted.kind,
        TransitionKind::Demote(DemotionTrigger::EscapeRate)
    );
    assert_eq!(demoted.to, Level::L0);
}

/// Rolling breach > 2% (n ≥ 20) demotes one level; n < 20 is noise; 1/50 =
/// 2% sits in the tolerated band; rate and breaker together yield exactly
/// one transition per evaluation.
#[test]
fn escape_rate_breach_demotes() {
    let now = fixed_now();
    let state = lane_state(Level::L2, Some("2026-11-01T00:00:00Z"), None);
    let demoted = decide(now, &state, &agg((50, 2), (50, 2), 0), &health(None, None)).unwrap();
    assert_eq!(
        demoted.kind,
        TransitionKind::Demote(DemotionTrigger::EscapeRate)
    );
    assert_eq!(demoted.to, Level::L1);
    assert!(demoted.reason.contains("4.0%"));
    assert!(demoted.reason.contains("50"));
    assert!(decide(now, &state, &agg((19, 5), (19, 5), 0), &health(None, None)).is_none());
    assert!(decide(now, &state, &agg((50, 1), (50, 1), 0), &health(None, None)).is_none());
    let single = decide(now, &state, &agg((50, 2), (50, 2), 1), &health(None, None)).unwrap();
    assert_eq!(
        single.kind,
        TransitionKind::Demote(DemotionTrigger::EscapeRate)
    );
}

/// A frozen-scenario escape after the last transition demotes once; the
/// consumed trigger never re-fires; a new frozen escape does.
#[test]
fn frozen_scenario_escape_demotes_once() {
    let now = fixed_now();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    let demoted = decide(now, &state, &agg((10, 0), (10, 0), 1), &health(None, None)).unwrap();
    assert_eq!(
        demoted.kind,
        TransitionKind::Demote(DemotionTrigger::FrozenEscape)
    );
    assert_eq!(demoted.to, Level::L0);
    assert!(demoted.reason.contains("frozen-scenario"));
    let applied = apply_transition(&state, &demoted);
    assert_eq!(applied.level, Level::L0);
    assert!(applied.demoted_at.is_some());
    let consumed = decide(now, &applied, &agg((0, 0), (0, 0), 0), &health(None, None));
    assert!(consumed.is_none());
    let l2 = lane_state(Level::L2, Some("2026-11-01T00:00:00Z"), None);
    let first = decide(now, &l2, &agg((0, 0), (0, 0), 1), &health(None, None)).unwrap();
    let after_first = apply_transition(&l2, &first);
    assert_eq!(after_first.level, Level::L1);
    assert!(
        decide(
            now,
            &after_first,
            &agg((0, 0), (0, 0), 0),
            &health(None, None)
        )
        .is_none()
    );
    let refire = decide(
        now,
        &after_first,
        &agg((0, 0), (0, 0), 1),
        &health(None, None),
    )
    .unwrap();
    assert_eq!(refire.to, Level::L0);
}

/// Main red over 24h demotes: onset ≥ 24h old and after the last transition
/// with a fresh record; a young streak, a pre-transition streak, and a
/// healed (green) record never trip.
#[test]
fn main_red_over_24h_demotes_once() {
    let now = fixed_now();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    let fresh = health(Some("2026-12-10T10:00:00Z"), Some("2026-12-11T11:00:00Z"));
    let demoted = decide(now, &state, &agg((0, 0), (0, 0), 0), &fresh).unwrap();
    assert_eq!(
        demoted.kind,
        TransitionKind::Demote(DemotionTrigger::MainRed)
    );
    assert_eq!(demoted.to, Level::L0);
    assert!(demoted.reason.contains("2026-12-10T10:00:00Z"));
    let young = health(Some("2026-12-10T13:30:00Z"), Some("2026-12-11T11:00:00Z"));
    assert!(decide(now, &state, &agg((0, 0), (0, 0), 0), &young).is_none());
    let consumed = health(Some("2026-10-01T00:00:00Z"), Some("2026-12-11T11:00:00Z"));
    assert!(decide(now, &state, &agg((0, 0), (0, 0), 0), &consumed).is_none());
    let healed = health(None, Some("2026-12-11T11:00:00Z"));
    assert!(decide(now, &state, &agg((0, 0), (0, 0), 0), &healed).is_none());
}

/// Absent or > 48h-stale main-health observations warn and never trip the
/// breaker — a watcher outage must not punish honest lanes.
#[test]
fn stale_or_absent_main_health_never_trips_breaker() {
    let now = fixed_now();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    assert!(decide(now, &state, &agg((0, 0), (0, 0), 0), &health(None, None)).is_none());
    let stale = health(Some("2026-12-01T00:00:00Z"), Some("2026-12-01T00:00:00Z"));
    assert!(decide(now, &state, &agg((0, 0), (0, 0), 0), &stale).is_none());
    let absent = MainHealthView::default();
    assert!(decide(now, &state, &agg((0, 0), (0, 0), 0), &absent).is_none());
}

/// The filtered fold binds aggregates to the last transition (strictly
/// after) and to frozen positive evidence only; unknown-bucket outcomes
/// stay in their own key, never in a lane's promotion denominator.
#[test]
fn filtered_fold_windows_by_transition_and_frozen_flag() {
    let events = vec![
        event("2026-11-01T00:00:00Z", Some("wai"), Some("afk"), None),
        event(
            "2026-11-02T00:00:00Z",
            Some("wai"),
            Some("afk"),
            Some(false),
        ),
        event("2026-11-03T00:00:00Z", Some("wai"), Some("afk"), Some(true)),
        event(
            "2026-11-04T00:00:00Z",
            Some("unknown"),
            Some("unknown"),
            None,
        ),
    ];
    let after = Utc.with_ymd_and_hms(2026, 11, 1, 12, 0, 0).unwrap();
    let since = escape_fold_filtered(
        &events,
        usize::MAX,
        &EscapeFilter {
            after: Some(after),
            frozen_only: false,
        },
    );
    assert_eq!(row_of(&since, "wai", "afk"), (2, 0));
    assert_eq!(row_of(&since, "unknown", "unknown"), (1, 0));
    let frozen = escape_fold_filtered(
        &events,
        usize::MAX,
        &EscapeFilter {
            after: Some(after),
            frozen_only: true,
        },
    );
    assert_eq!(frozen.per_repo_lane.len(), 1);
    assert_eq!(row_of(&frozen, "wai", "afk"), (1, 0));
}

/// Red-since is the first red observation after the last green; malformed
/// lines never poison the derivation.
#[test]
fn main_health_red_since_follows_last_green() {
    let record = concat!(
        r#"{"ts":"2026-12-01T00:00:00Z","verdict":"red"}"#,
        "\n",
        r#"{"ts":"2026-12-02T00:00:00Z","verdict":"red"}"#,
        "\n",
        r#"{"ts":"2026-12-03T00:00:00Z","verdict":"green"}"#,
        "\n",
        r#"{"ts":"2026-12-04T00:00:00Z","verdict":"red"}"#,
        "\n",
    );
    let view = health_view(record);
    assert_eq!(view.observations, 4);
    assert_eq!(view.red_since.as_deref(), Some("2026-12-04T00:00:00Z"));
    assert_eq!(view.newest.as_deref(), Some("2026-12-04T00:00:00Z"));
    let open = health_view(r#"{"ts":"2026-12-01T00:00:00Z","verdict":"red"}"#);
    assert_eq!(open.red_since.as_deref(), Some("2026-12-01T00:00:00Z"));
    let healed = health_view(r#"{"ts":"2026-12-01T00:00:00Z","verdict":"green"}"#);
    assert!(healed.red_since.is_none());
    let garbage = health_view("not json\n{\"ts\":\"2026-12-05T00:00:00Z\",\"verdict\":\"red\"}\n");
    assert_eq!(garbage.observations, 1);
    assert_eq!(garbage.red_since.as_deref(), Some("2026-12-05T00:00:00Z"));
}

/// `lower` never raises or holds: equal, higher, and the L0 floor are
/// rejected naming the current level, and the state file is unchanged.
#[test]
fn human_override_cannot_raise_level() {
    let dir = root();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    let path = save_state(dir.path(), &state).unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    let equal = LowerRequest {
        repo: "wai".to_string(),
        lane: "afk".to_string(),
        to: Some("L1".to_string()),
        by: None,
    };
    let err = lower_in(dir.path(), &equal).unwrap_err();
    assert!(err.to_string().contains("L1"));
    assert!(err.to_string().contains("never raises"));
    let raise = LowerRequest {
        to: Some("L2".to_string()),
        ..equal.clone()
    };
    assert!(lower_in(dir.path(), &raise).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    let floored_dir = root();
    save_state(floored_dir.path(), &implicit_state("wai", "afk")).unwrap();
    let floor = LowerRequest {
        repo: "wai".to_string(),
        lane: "afk".to_string(),
        to: None,
        by: None,
    };
    let floored = lower_in(floored_dir.path(), &floor).unwrap_err();
    assert!(floored.to_string().contains("L0 floor"));
    assert!(lower_in(floored_dir.path(), &equal).is_err());
}

/// A valid lower records `override = {level, by, at}`, counts as a
/// transition, and keeps the promotion timestamps as the audit trail.
#[test]
fn override_lowers_and_is_recorded() {
    let dir = root();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    save_state(dir.path(), &state).unwrap();
    let request = LowerRequest {
        repo: "wai".to_string(),
        lane: "afk".to_string(),
        to: Some("L0".to_string()),
        by: Some("sasha".to_string()),
    };
    lower_in(dir.path(), &request).unwrap();
    let lowered = load_state(dir.path(), "wai", "afk").unwrap().unwrap();
    assert_eq!(lowered.level, Level::L0);
    let record = lowered.override_record.as_ref().unwrap().clone();
    assert_eq!(record.level, Level::L0);
    assert_eq!(record.by, "sasha");
    assert!(chrono::DateTime::parse_from_rfc3339(&record.at).is_ok());
    assert_eq!(lowered.demoted_at.as_deref(), Some(record.at.as_str()));
    assert_eq!(lowered.promoted_at.as_deref(), Some("2026-11-01T00:00:00Z"));
    let expected = record
        .at
        .parse::<DateTime<Utc>>()
        .map(|ts| ts.with_timezone(&Utc))
        .unwrap();
    assert_eq!(last_transition(&lowered), Some(expected));
}

/// Promotion resumes from the lowered level under the normal rules, and the
/// override record remains in state after re-promotion.
#[test]
fn promotion_resumes_after_override() {
    let dir = root();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    save_state(dir.path(), &state).unwrap();
    let request = LowerRequest {
        repo: "wai".to_string(),
        lane: "afk".to_string(),
        to: Some("L0".to_string()),
        by: Some("sasha".to_string()),
    };
    lower_in(dir.path(), &request).unwrap();
    let lowered = load_state(dir.path(), "wai", "afk").unwrap().unwrap();
    let now = fixed_now();
    assert!(
        decide(
            now,
            &lowered,
            &agg((19, 0), (19, 0), 0),
            &health(None, None)
        )
        .is_none()
    );
    let promoted = decide(
        now,
        &lowered,
        &agg((20, 0), (20, 0), 0),
        &health(None, None),
    )
    .unwrap();
    assert_eq!(promoted.to, Level::L1);
    let resumed = apply_transition(&lowered, &promoted);
    assert_eq!(resumed.level, Level::L1);
    assert!(resumed.promoted_at.is_some());
    let audit = resumed.override_record.as_ref().unwrap().clone();
    assert_eq!(audit.level, Level::L0);
    assert_eq!(audit.by, "sasha");
}

/// An absent state file is implicit L0: status reports the lane from
/// metrics, writes nothing, and the autonomy directory stays absent.
#[test]
fn absent_state_file_is_implicit_l0() {
    let dir = root();
    assert!(load_state(dir.path(), "wai", "afk").unwrap().is_none());
    let empty = status_report(dir.path()).unwrap();
    assert!(empty.lanes.is_empty());
    assert!(!dir.path().join(".wai/autonomy").exists());
    append_outcome(&dir, "wai", "afk");
    append_outcome(&dir, "wai", "afk");
    let report = status_report(dir.path()).unwrap();
    let row = lane_row(&report, "wai", "afk");
    assert_eq!(row.level, Level::L0);
    assert!(row.last_transition.is_none());
    assert_eq!(row.since_transition.observations, 2);
    assert!(!dir.path().join(".wai/autonomy").exists());
}

/// Unparseable TOML, unknown fields, out-of-range levels, and slug-mismatched
/// keys all fail safe naming the file — status refuses to render them.
#[test]
fn invalid_level_state_fails_safe() {
    let dir = root();
    let autonomy = dir.path().join(".wai/autonomy");
    std::fs::create_dir_all(&autonomy).unwrap();
    let path = autonomy.join("wai__afk.toml");
    std::fs::write(&path, "not toml ===").unwrap();
    assert!(load_state(dir.path(), "wai", "afk").is_err());
    std::fs::write(
        &path,
        "schema_version = 1\nrepo = \"wai\"\nlane = \"afk\"\nlevel = \"L1\"\nextra = 1\n",
    )
    .unwrap();
    assert!(load_state(dir.path(), "wai", "afk").is_err());
    std::fs::write(
        &path,
        "schema_version = 1\nrepo = \"wai\"\nlane = \"afk\"\nlevel = \"L9\"\n",
    )
    .unwrap();
    assert!(load_state(dir.path(), "wai", "afk").is_err());
    std::fs::write(
        &path,
        "schema_version = 1\nrepo = \"wai\"\nlane = \"design\"\nlevel = \"L1\"\n",
    )
    .unwrap();
    let err = load_state(dir.path(), "wai", "afk").unwrap_err();
    assert!(err.to_string().contains("wai__afk.toml"));
    assert!(status_report(dir.path()).is_err());
}

/// Status is the read-only surface: level, aggregates, next-threshold
/// distance, and the absent-watcher warning, with nothing written.
#[test]
fn status_reports_level_aggregates_and_threshold() {
    let dir = root();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    save_state(dir.path(), &state).unwrap();
    append_outcome(&dir, "wai", "afk");
    let report = status_report(dir.path()).unwrap();
    let row = lane_row(&report, "wai", "afk");
    assert_eq!(row.level, Level::L1);
    assert_eq!(row.last_transition.as_deref(), Some("2026-11-01T00:00:00Z"));
    assert_eq!(row.since_transition.observations, 1);
    assert_eq!(row.rolling_window.observations, 1);
    let threshold = row.next_threshold.as_ref().unwrap();
    assert_eq!(threshold.to, Level::L2);
    assert_eq!(threshold.needed, 50);
    assert_eq!(threshold.remaining, 49);
    assert!(row.pending.is_none());
    assert!(report.main_health.stale);
    assert!(
        report
            .main_health
            .warning
            .as_deref()
            .unwrap_or("")
            .contains("absent")
    );
}

/// A promotion is exactly one reviewable file diff: level, promoted_at, and
/// a reason naming the figures — and nothing else appears on disk.
#[test]
fn transition_writes_one_file_diff_with_reason() {
    let dir = root();
    let state = implicit_state("wai", "afk");
    let promoted = decide(
        fixed_now(),
        &state,
        &agg((20, 0), (20, 0), 0),
        &health(None, None),
    )
    .unwrap();
    let next = apply_transition(&state, &promoted);
    let path = save_state(dir.path(), &next).unwrap();
    assert!(path.ends_with("wai__afk.toml"));
    let reread = load_state(dir.path(), "wai", "afk").unwrap().unwrap();
    assert_eq!(reread.level, Level::L1);
    assert!(reread.promoted_at.is_some());
    assert!(
        reread
            .reason
            .as_deref()
            .unwrap_or("")
            .contains("20 outcomes")
    );
    let entries: Vec<_> = std::fs::read_dir(dir.path().join(".wai/autonomy"))
        .unwrap()
        .collect();
    assert_eq!(entries.len(), 1);
}

/// Same inputs → same decision: the evaluator is a pure function.
#[test]
fn pure_decide_is_deterministic() {
    let now = fixed_now();
    let state = lane_state(Level::L1, Some("2026-11-01T00:00:00Z"), None);
    let input = agg((50, 1), (50, 1), 0);
    let watcher = health(Some("2026-12-10T10:00:00Z"), Some("2026-12-11T11:00:00Z"));
    assert_eq!(
        decide(now, &state, &input, &watcher),
        decide(now, &state, &input, &watcher)
    );
    let mut demotion_input = input;
    demotion_input.rolling = Window {
        observations: 50,
        escapes: 2,
    };
    assert_eq!(
        decide(now, &state, &demotion_input, &watcher),
        decide(now, &state, &demotion_input, &watcher)
    );
}

/// Stale watcher stamps come from relative time so the fixture stays valid.
#[test]
fn stale_main_health_surfaces_in_status_summary() {
    let dir = root();
    let stale_ts =
        (Utc::now() - TimeDelta::hours(50)).to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
    let record = format!(
        "{}\n",
        json!({"ts": stale_ts, "commit": "abc", "verdict": "red", "oracle": "just test", "source": "ci"})
    );
    let autonomy = dir.path().join(".wai/autonomy");
    std::fs::create_dir_all(&autonomy).unwrap();
    std::fs::write(autonomy.join("main-health.jsonl"), record).unwrap();
    let report = status_report(dir.path()).unwrap();
    assert!(report.main_health.stale);
    assert_eq!(report.main_health.observations, 1);
    assert!(
        report
            .main_health
            .warning
            .as_deref()
            .unwrap_or("")
            .contains("stale")
    );
    assert_eq!(
        report.main_health.red_since.as_deref(),
        Some(stale_ts.as_str())
    );
}
