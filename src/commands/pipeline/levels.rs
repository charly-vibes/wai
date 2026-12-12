//! Purpose: autonomy level state and the pure transition evaluator
//! (wai-vqd8.10 + wai-vqd8.18, EGRP Q7/§L/G8) — `wai autonomy lower` and
//! `wai autonomy status`.
//! Responsibilities: the tracked per-(repo × lane) TOML state at
//! `.wai/autonomy/<repo>__<lane>.toml` (slug-matched filename, absent file =
//! implicit L0, invalid state fails safe naming the file); the pure `decide`
//! over (aggregates, level state, main-health view, now) implementing the
//! Q7 thresholds — L0→L1 at ≥ 20 outcomes with 0 escapes, L1→L2 at ≥ 50
//! with rate < 3%, demotion one level at rolling rate > 2% (n ≥ 20) or on a
//! breaker (frozen-scenario escape, main red > 24h), at most one transition
//! per evaluation, breakers consumed by the last-transition comparison and
//! positive evidence only; the monotone human override (`lower` never
//! raises, records `override = {level, by, at}`); the read-only status
//! surface with aggregates, next-threshold distance, and watcher warnings.
//! Rationale: the add-autonomy-levels openspec design keeps verdicts in a
//! git-tracked one-file-per-lane audit trail whose git diff is the review
//! record, consumes metrics only through the Arbiter aggregate fold
//! (`metrics::load_report` and its filtered parameterization — the event
//! store is never parsed here), and splits windows asymmetrically:
//! promotion re-earns on outcomes since the last transition while demotion
//! stays on the rolling last-50 so a still-leaking lane keeps falling (one
//! level per evaluation, floor L0, the G7 trigger recorded in the state
//! reason for the digest tickets to file).

use chrono::{DateTime, SecondsFormat, Utc};
use miette::{IntoDiagnostic, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use super::metrics::{self, DEFAULT_WINDOW, EscapeFilter, MetaReport, MetricsReport};
use crate::cli::AutonomyCommands;
use crate::commands::require_project;

/// Promotion/demotion and breaker constants (Q7 thresholds, EGRP v0.3 §L).
const ALL_OUTCOMES: usize = usize::MAX;
const PROMOTE_L1_OUTCOMES: usize = 20;
const PROMOTE_L2_OUTCOMES: usize = 50;
const PROMOTE_L2_RATE_PCT: usize = 3;
const DEMOTE_MIN_OUTCOMES: usize = 20;
const DEMOTE_RATE_PCT: usize = 2;
const RATE_DENOMINATOR: usize = 100;
const MAIN_RED_HOURS: i64 = 24;
const MAIN_STALE_HOURS: i64 = 48;

/// Autonomy level of one (repo × lane): ordered, monotone under the CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Level {
    L0,
    L1,
    L2,
}

impl Level {
    /// One step down; `None` at the floor.
    pub(crate) fn lower(self) -> Option<Level> {
        match self {
            Level::L0 => None,
            Level::L1 => Some(Level::L0),
            Level::L2 => Some(Level::L1),
        }
    }
}

impl std::fmt::Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

/// The recorded human override: `wai autonomy lower`'s audit trail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OverrideRecord {
    pub(crate) level: Level,
    pub(crate) by: String,
    pub(crate) at: String,
}

/// Level state for one (repo × lane) — the tracked verdict file's schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LevelState {
    pub(crate) schema_version: u8,
    pub(crate) repo: String,
    pub(crate) lane: String,
    pub(crate) level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) promoted_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) demoted_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
    #[serde(rename = "override", default, skip_serializing_if = "Option::is_none")]
    pub(crate) override_record: Option<OverrideRecord>,
}

/// Closed-outcome counts over one window of the aggregate fold.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Window {
    pub(crate) observations: usize,
    pub(crate) escapes: usize,
}

impl Window {
    /// Escape rate over the window; zero on an empty window.
    fn rate(&self) -> f64 {
        if self.observations == 0 {
            0.0
        } else {
            self.escapes as f64 / self.observations as f64
        }
    }
}

/// The evaluator's aggregate input for one (repo × lane), already bound to
/// the state's current last transition by `lane_figures`.
///
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LaneAggregates {
    /// Outcomes strictly after the last transition (store start when none).
    pub(crate) since: Window,
    /// Rolling last min(50, n) outcomes (the demotion window).
    pub(crate) rolling: Window,
    /// Frozen-scenario escapes after the last transition (breaker trigger).
    pub(crate) frozen_since: usize,
}

/// Derived main-health view: red-since and newest observation timestamps.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub(crate) struct MainHealthView {
    pub(crate) observations: usize,
    pub(crate) red_since: Option<String>,
    pub(crate) newest: Option<String>,
}

/// What tripped a demotion — the G7 item's trigger, named in the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DemotionTrigger {
    EscapeRate,
    FrozenEscape,
    MainRed,
}

/// Kind of the one transition an evaluation or override applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TransitionKind {
    Promote,
    Demote(DemotionTrigger),
    Override(OverrideRecord),
}

/// The decided move: at most one per evaluation (Q7, design CORR-001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Transition {
    pub(crate) kind: TransitionKind,
    pub(crate) to: Level,
    pub(crate) reason: String,
    pub(crate) at: String,
}

/// The pure transition decision (heavily tested, no I/O).
///
/// At most one transition per evaluation: demotion is protective and wins
/// over promotion; a lane at L0 can only promote. Breaker consumption is
/// the last-transition comparison — the aggregates arrive bound to the
/// current last transition, so a consumed trigger stops appearing (its ts
/// precedes the new transition) and a new trigger (a later frozen escape, a
/// green-then-red streak) fires again.
pub(crate) fn decide(
    now: DateTime<Utc>,
    state: &LevelState,
    agg: &LaneAggregates,
    health: &MainHealthView,
) -> Option<Transition> {
    if state.level == Level::L0 {
        return promotion(now, state, &agg.since);
    }
    rate_breach(now, state, &agg.rolling)
        .or_else(|| frozen_breaker(now, state, agg.frozen_since))
        .or_else(|| main_red_breaker(now, state, health))
        .or_else(|| promotion(now, state, &agg.since))
}

/// Demotion (a): escape rate above 2% over the rolling last min(50, n)
/// outcomes with n ≥ 20 (Q7: 1/50 = 2% stays in the tolerated band).
fn rate_breach(now: DateTime<Utc>, state: &LevelState, rolling: &Window) -> Option<Transition> {
    let to = state.level.lower()?;
    let breach = rolling.observations >= DEMOTE_MIN_OUTCOMES
        && rolling.escapes * RATE_DENOMINATOR > rolling.observations * DEMOTE_RATE_PCT;
    breach.then(|| Transition {
        kind: TransitionKind::Demote(DemotionTrigger::EscapeRate),
        to,
        reason: format!(
            "demoted: escape rate {:.1}% over rolling last {} outcomes > {DEMOTE_RATE_PCT}% ({} escapes)",
            rolling.rate() * 100.0,
            rolling.observations,
            rolling.escapes
        ),
        at: stamp(now),
    })
}

/// Demotion (b): a frozen-scenario escape after the last transition —
/// positive evidence only (`frozen_scenario: true`; an absent flag never
/// trips), consumed by the last-transition comparison.
fn frozen_breaker(
    now: DateTime<Utc>,
    state: &LevelState,
    frozen_since: usize,
) -> Option<Transition> {
    let to = state.level.lower()?;
    (frozen_since > 0).then(|| Transition {
        kind: TransitionKind::Demote(DemotionTrigger::FrozenEscape),
        to,
        reason: format!(
            "demoted: frozen-scenario escape after last transition ({frozen_since} recorded)"
        ),
        at: stamp(now),
    })
}

/// Demotion (c): main red over 24h — streak onset ≥ 24h old and after the
/// last transition, from a fresh (≤ 48h) main-health record; stale or
/// absent observations warn and never trip.
fn main_red_breaker(
    now: DateTime<Utc>,
    state: &LevelState,
    health: &MainHealthView,
) -> Option<Transition> {
    let to = state.level.lower()?;
    let red = health.red_since.as_deref().and_then(parse_ts)?;
    let fresh = health
        .newest
        .as_deref()
        .and_then(parse_ts)
        .is_some_and(|newest| now.signed_duration_since(newest).num_hours() <= MAIN_STALE_HOURS);
    let onset_old = now.signed_duration_since(red).num_hours() >= MAIN_RED_HOURS;
    let after_transition = last_transition(state).is_none_or(|last| red > last);
    (fresh && onset_old && after_transition).then(|| Transition {
        kind: TransitionKind::Demote(DemotionTrigger::MainRed),
        to,
        reason: format!(
            "demoted: main red since {} over {MAIN_RED_HOURS}h",
            stamp(red)
        ),
        at: stamp(now),
    })
}

/// Promotion windows count outcomes strictly after the last transition
/// (store start if none): L0→L1 needs ≥ 20 with 0 escapes; L1→L2 needs ≥ 50
/// with rate < 3% (Q7 integer check: 1/50 = 2% promotes, 2/50 = 4% does
/// not; exact comparisons use integer math, never float thresholds).
fn promotion(now: DateTime<Utc>, state: &LevelState, since: &Window) -> Option<Transition> {
    let (to, reason) = match state.level {
        Level::L0 if since.observations >= PROMOTE_L1_OUTCOMES && since.escapes == 0 => (
            Level::L1,
            format!(
                "promoted: {} outcomes since last transition, 0 escapes",
                since.observations
            ),
        ),
        Level::L1
            if since.observations >= PROMOTE_L2_OUTCOMES
                && since.escapes * RATE_DENOMINATOR < since.observations * PROMOTE_L2_RATE_PCT =>
        {
            (
                Level::L2,
                format!(
                    "promoted: {} outcomes since last transition, escape rate {:.1}% < {PROMOTE_L2_RATE_PCT}%",
                    since.observations,
                    since.rate() * 100.0,
                ),
            )
        }
        _ => return None,
    };
    Some(Transition {
        kind: TransitionKind::Promote,
        to,
        reason,
        at: stamp(now),
    })
}

/// Apply the one transition to state: the level moves, the matching
/// transition timestamp and the figure-naming reason are recorded.
///
/// The override record stays in the file after later re-promotion (audit).
pub(crate) fn apply_transition(state: &LevelState, transition: &Transition) -> LevelState {
    let mut next = state.clone();
    next.level = transition.to;
    match &transition.kind {
        TransitionKind::Promote => next.promoted_at = Some(transition.at.clone()),
        TransitionKind::Demote(_) => next.demoted_at = Some(transition.at.clone()),
        TransitionKind::Override(record) => {
            next.demoted_at = Some(transition.at.clone());
            next.override_record = Some(record.clone());
        }
    }
    next.reason = Some(transition.reason.clone());
    next
}

/// RFC3339 UTC stamp with Z suffix (the design's state-file format).
fn stamp(now: DateTime<Utc>) -> String {
    now.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

fn parse_ts(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|ts| ts.with_timezone(&Utc))
}

/// Last transition = max(promoted_at, demoted_at, override.at).
pub(crate) fn last_transition(state: &LevelState) -> Option<DateTime<Utc>> {
    let stamps = [
        state.promoted_at.as_deref(),
        state.demoted_at.as_deref(),
        state
            .override_record
            .as_ref()
            .map(|record| record.at.as_str()),
    ];
    stamps.into_iter().flatten().filter_map(parse_ts).max()
}

/// Slug rule: lowercase [a-z0-9._-]; any other character becomes `-`.
fn slug(raw: &str) -> String {
    raw.chars()
        .map(|c| match c.to_ascii_lowercase() {
            c @ 'a'..='z' | c @ '0'..='9' | c @ '.' | c @ '_' | c @ '-' => c,
            _ => '-',
        })
        .collect()
}

fn autonomy_dir(project_root: &Path) -> PathBuf {
    crate::config::wai_dir(project_root).join("autonomy")
}

fn state_path(project_root: &Path, repo: &str, lane: &str) -> PathBuf {
    autonomy_dir(project_root).join(format!("{}__{}.toml", slug(repo), slug(lane)))
}

/// Load the lane's state; an absent file is implicit L0 and writes nothing.
///
/// Any parse, schema, or slug mismatch fails safe naming the file.
pub(crate) fn load_state(
    project_root: &Path,
    repo: &str,
    lane: &str,
) -> Result<Option<LevelState>> {
    let path = state_path(project_root, repo, lane);
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| miette::miette!("cannot read autonomy level file {}: {e}", path.display()))?;
    let state: LevelState = toml::from_str(&text)
        .map_err(|e| miette::miette!("invalid autonomy level file {}: {e}", path.display()))?;
    validate_state(&state, &path, repo, lane)?;
    Ok(Some(state))
}

/// Fail-safe validation: schema pin and the raw keys' slug-match to the
/// filename (EDGE-003: a mismatched file is invalid, never honored).
fn validate_state(state: &LevelState, path: &Path, repo: &str, lane: &str) -> Result<()> {
    if state.schema_version != 1 {
        bail!(
            "autonomy level file {}: unsupported schema_version {}",
            path.display(),
            state.schema_version
        );
    }
    if slug(&state.repo) != slug(repo) || slug(&state.lane) != slug(lane) {
        bail!(
            "autonomy level file {}: repo/lane {}/{} do not slug-match the filename",
            path.display(),
            state.repo,
            state.lane
        );
    }
    Ok(())
}

/// Write the one-lane state file (the reviewable git diff of a transition).
pub(crate) fn save_state(project_root: &Path, state: &LevelState) -> Result<PathBuf> {
    std::fs::create_dir_all(autonomy_dir(project_root)).into_diagnostic()?;
    let path = state_path(project_root, &state.repo, &state.lane);
    let body = toml::to_string_pretty(state).map_err(|e| miette::miette!("{e}"))?;
    std::fs::write(&path, body).into_diagnostic()?;
    Ok(path)
}

/// The implicit state of a lane with no file yet: L0, no timestamps.
pub(crate) fn implicit_state(repo: &str, lane: &str) -> LevelState {
    LevelState {
        schema_version: 1,
        repo: repo.to_string(),
        lane: lane.to_string(),
        level: Level::L0,
        promoted_at: None,
        demoted_at: None,
        reason: None,
        override_record: None,
    }
}

/// One key's window figures from the fold report, zeroed when absent.
fn lane_window(report: &MetricsReport, repo: &str, lane: &str) -> Window {
    report
        .escapes
        .per_repo_lane
        .iter()
        .find(|key| key.repo == repo && key.lane == lane)
        .map(|key| Window {
            observations: key.observations,
            escapes: key.escapes,
        })
        .unwrap_or_default()
}

/// The evaluator's figures for one (repo × lane), all from the aggregate
/// fold: the rolling demotion window, the since-transition promotion
/// window, and the frozen-scenario breaker count.
fn lane_aggregates(
    project_root: &Path,
    repo: &str,
    lane: &str,
    last: Option<DateTime<Utc>>,
) -> Result<LaneAggregates> {
    let rolling = metrics::load_report(project_root, Some(DEFAULT_WINDOW))?;
    let since = metrics::load_report_filtered(
        project_root,
        Some(ALL_OUTCOMES),
        &EscapeFilter {
            after: last,
            frozen_only: false,
        },
    )?;
    let frozen = metrics::load_report_filtered(
        project_root,
        Some(ALL_OUTCOMES),
        &EscapeFilter {
            after: last,
            frozen_only: true,
        },
    )?;
    Ok(LaneAggregates {
        rolling: lane_window(&rolling, repo, lane),
        since: lane_window(&since, repo, lane),
        frozen_since: lane_window(&frozen, repo, lane).observations,
    })
}

/// One appended observation of the tests-pass oracle on main's tip.
#[derive(Debug, Deserialize)]
struct MainObservation {
    ts: String,
    verdict: MainVerdict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum MainVerdict {
    Red,
    Green,
}

/// Red-since = the first red observation after the last green (a green
/// after reds resets the streak); newest = the last observation's ts.
///
/// Malformed lines are skipped: a crashed writer never trips the breaker.
pub(crate) fn health_view(text: &str) -> MainHealthView {
    let mut view = MainHealthView::default();
    for line in text.lines() {
        let Ok(observation) = serde_json::from_str::<MainObservation>(line.trim()) else {
            continue;
        };
        view.observations += 1;
        view.newest = Some(observation.ts.clone());
        if observation.verdict == MainVerdict::Green {
            view.red_since = None;
        } else if view.red_since.is_none() {
            view.red_since = Some(observation.ts);
        }
    }
    view
}

fn main_health_path(project_root: &Path) -> PathBuf {
    autonomy_dir(project_root).join("main-health.jsonl")
}

/// Read the main-health record out-of-band: an absent record is an empty
/// view that warns and never trips the breaker.
fn load_main_health(project_root: &Path) -> Result<MainHealthView> {
    let path = main_health_path(project_root);
    if !path.exists() {
        return Ok(MainHealthView::default());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| miette::miette!("cannot read main-health record {}: {e}", path.display()))?;
    Ok(health_view(&text))
}

/// Per-lane status row (the `--json` contract, spec 5.1).
#[derive(Debug, Serialize)]
pub(crate) struct LaneStatus {
    pub(crate) repo: String,
    pub(crate) lane: String,
    pub(crate) level: Level,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_transition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) override_record: Option<OverrideRecord>,
    pub(crate) since_transition: Window,
    pub(crate) rolling_window: WindowSummary,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) next_threshold: Option<ThresholdDistance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pending: Option<PendingTransition>,
}

/// The rolling demotion window with its escape rate stated.
#[derive(Debug, Serialize)]
pub(crate) struct WindowSummary {
    pub(crate) observations: usize,
    pub(crate) escapes: usize,
    pub(crate) rate: f64,
}

/// Distance to the next promotion threshold.
#[derive(Debug, Serialize)]
pub(crate) struct ThresholdDistance {
    pub(crate) to: Level,
    pub(crate) have: usize,
    pub(crate) needed: usize,
    pub(crate) remaining: usize,
    pub(crate) escapes: usize,
}

/// What the next evaluation would decide (status is read-only; nothing is
/// applied or written from the status surface).
#[derive(Debug, Serialize)]
pub(crate) struct PendingTransition {
    pub(crate) kind: String,
    pub(crate) to: Level,
    pub(crate) reason: String,
}

/// Repo-wide main-health summary with the stale/absent watcher warning.
#[derive(Debug, Serialize)]
pub(crate) struct HealthSummary {
    pub(crate) observations: usize,
    pub(crate) newest: Option<String>,
    pub(crate) red_since: Option<String>,
    pub(crate) stale: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) warning: Option<String>,
}

/// The status document (spec 5.1: per-(repo × lane) level, aggregates,
/// main-health summary, META rate read-only — surfaced per key, never
/// thresholded, Q7/EXCL-001).
#[derive(Debug, Serialize)]
pub(crate) struct StatusReport {
    pub(crate) lanes: Vec<LaneStatus>,
    pub(crate) meta: MetaReport,
    pub(crate) main_health: HealthSummary,
}

/// Per-lane inputs shared across one status run.
struct StatusInput {
    now: DateTime<Utc>,
    health: MainHealthView,
}

/// The read-only status document: one row per known (repo × lane) — state
/// files plus metric keys — with an invalid state file failing safe.
pub(crate) fn status_report(project_root: &Path) -> Result<StatusReport> {
    let now = Utc::now();
    let health = load_main_health(project_root)?;
    let mut keys = state_keys(project_root)?;
    keys.extend(metric_keys(project_root)?);
    keys.sort();
    keys.dedup();
    let meta = metrics::load_report(project_root, Some(DEFAULT_WINDOW))?.meta;
    let lanes = keys
        .iter()
        .map(|key| {
            lane_status(
                project_root,
                key,
                &StatusInput {
                    now,
                    health: health.clone(),
                },
            )
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(StatusReport {
        lanes,
        meta,
        main_health: health_summary(&health, now),
    })
}

/// The read-only per-lane row: level (implicit L0 when no file), last
/// transition, aggregates, next-threshold distance, pending decision.
fn lane_status(
    project_root: &Path,
    key: &(String, String),
    input: &StatusInput,
) -> Result<LaneStatus> {
    let (repo, lane) = key;
    let state = load_state(project_root, repo, lane)?.unwrap_or_else(|| implicit_state(repo, lane));
    let last = last_transition(&state);
    let agg = lane_aggregates(project_root, repo, lane, last)?;
    let pending =
        decide(input.now, &state, &agg, &input.health).map(|transition| PendingTransition {
            kind: kind_label(&transition.kind),
            to: transition.to,
            reason: transition.reason,
        });
    Ok(LaneStatus {
        repo: repo.clone(),
        lane: lane.clone(),
        level: state.level,
        last_transition: last.map(stamp),
        override_record: state.override_record.clone(),
        since_transition: agg.since,
        rolling_window: WindowSummary {
            observations: agg.rolling.observations,
            escapes: agg.rolling.escapes,
            rate: agg.rolling.rate(),
        },
        next_threshold: next_threshold(state.level, &agg.since),
        pending,
    })
}

fn kind_label(kind: &TransitionKind) -> String {
    match kind {
        TransitionKind::Promote => "promote".to_string(),
        TransitionKind::Demote(DemotionTrigger::EscapeRate) => "demote:escape_rate".to_string(),
        TransitionKind::Demote(DemotionTrigger::FrozenEscape) => "demote:frozen_escape".to_string(),
        TransitionKind::Demote(DemotionTrigger::MainRed) => "demote:main_red".to_string(),
        TransitionKind::Override(_) => "override".to_string(),
    }
}

fn next_threshold(level: Level, since: &Window) -> Option<ThresholdDistance> {
    let needed = match level {
        Level::L0 => PROMOTE_L1_OUTCOMES,
        Level::L1 => PROMOTE_L2_OUTCOMES,
        Level::L2 => return None,
    };
    Some(ThresholdDistance {
        to: match level {
            Level::L0 => Level::L1,
            _ => Level::L2,
        },
        have: since.observations,
        needed,
        remaining: needed.saturating_sub(since.observations),
        escapes: since.escapes,
    })
}

fn health_summary(health: &MainHealthView, now: DateTime<Utc>) -> HealthSummary {
    let stale = health
        .newest
        .as_deref()
        .and_then(parse_ts)
        .is_none_or(|newest| now.signed_duration_since(newest).num_hours() > MAIN_STALE_HOURS);
    let warning = if health.newest.is_none() {
        Some(
            "main-health watcher absent: main-red breaker disabled (absent observations never trip)"
                .to_string(),
        )
    } else if stale {
        Some(
            "main-health watcher stale (> 48h): main-red breaker disabled (stale observations never trip)"
                .to_string(),
        )
    } else {
        None
    };
    HealthSummary {
        observations: health.observations,
        newest: health.newest.clone(),
        red_since: health.red_since.clone(),
        stale,
        warning,
    }
}

/// (repo, lane) keys of the existing state files (`<repo>__<lane>.toml`).
fn state_keys(project_root: &Path) -> Result<Vec<(String, String)>> {
    let dir = autonomy_dir(project_root);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut keys = Vec::new();
    for entry in std::fs::read_dir(&dir).into_diagnostic()? {
        let path = entry.into_diagnostic()?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if let Some((repo, lane)) = name
            .strip_suffix(".toml")
            .and_then(|stem| stem.split_once("__"))
        {
            keys.push((repo.to_string(), lane.to_string()));
        }
    }
    Ok(keys)
}

/// (repo, lane) keys with recorded outcomes (provenance buckets excluded).
fn metric_keys(project_root: &Path) -> Result<Vec<(String, String)>> {
    let report = metrics::load_report(project_root, Some(DEFAULT_WINDOW))?;
    Ok(report
        .escapes
        .per_repo_lane
        .iter()
        .filter(|key| key.repo != "unknown" && key.lane != "unknown")
        .map(|key| (key.repo.clone(), key.lane.clone()))
        .collect())
}

/// Arguments of one `wai autonomy lower` invocation.
#[derive(Debug, Clone)]
pub(crate) struct LowerRequest {
    pub(crate) repo: String,
    pub(crate) lane: String,
    pub(crate) to: Option<String>,
    pub(crate) by: Option<String>,
}

/// `wai autonomy` dispatch.
pub(crate) fn run_autonomy(cmd: AutonomyCommands) -> Result<()> {
    let project_root = require_project()?;
    match cmd {
        AutonomyCommands::Lower { repo, lane, to, by } => {
            lower_in(&project_root, &LowerRequest { repo, lane, to, by })
        }
        AutonomyCommands::Status { json } => cmd_status(&project_root, json),
    }
}

/// The monotone human override: lower only — equal or higher targets (and
/// the L0 floor without `--to`) are rejected naming the current level.
///
/// The override is recorded and counts as a transition: promotion windows
/// restart from it.
pub(crate) fn lower_in(project_root: &Path, request: &LowerRequest) -> Result<()> {
    let LowerRequest { repo, lane, to, by } = request;
    let stored = load_state(project_root, repo, lane)?;
    let state = stored.unwrap_or_else(|| implicit_state(repo, lane));
    let target = match to {
        Some(raw) => parse_level(raw)?,
        None => state
            .level
            .lower()
            .ok_or_else(|| miette::miette!("{repo}/{lane} is already at the L0 floor"))?,
    };
    if target >= state.level {
        bail!(
            "{repo}/{lane} is at {}: `lower` never raises or holds a level (requested {target})",
            state.level
        );
    }
    let record = OverrideRecord {
        level: target,
        by: by.clone().unwrap_or_else(|| git_user(project_root)),
        at: stamp(Utc::now()),
    };
    let transition = Transition {
        kind: TransitionKind::Override(record.clone()),
        to: target,
        reason: format!("lowered to {target} by human override ({})", record.by),
        at: record.at.clone(),
    };
    let next = apply_transition(&state, &transition);
    let path = save_state(project_root, &next)?;
    println!(
        "{repo}/{lane} lowered: {} → {target} (recorded in {})",
        state.level,
        path.display()
    );
    Ok(())
}

/// Parse `--to L<n>` (case-insensitive).
fn parse_level(raw: &str) -> Result<Level> {
    let parsed = match raw.trim().to_uppercase().as_str() {
        "L0" => Some(Level::L0),
        "L1" => Some(Level::L1),
        "L2" => Some(Level::L2),
        _ => None,
    };
    parsed.ok_or_else(|| miette::miette!("--to must be one of L0, L1, L2 (got {raw})"))
}

/// Override author from git config (`--by` overrides it); unknown when unset.
fn git_user(project_root: &Path) -> String {
    std::process::Command::new("git")
        .current_dir(project_root)
        .args(["config", "--get", "user.name"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// `wai autonomy status [--json]`: the read-only level/aggregate surface.
fn cmd_status(project_root: &Path, json: bool) -> Result<()> {
    let report = status_report(project_root)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).into_diagnostic()?
        );
    } else {
        print!("{}", render_status(&report));
    }
    Ok(())
}

/// Human rendering: one block per lane plus the watcher summary.
fn render_status(report: &StatusReport) -> String {
    let mut out = String::new();
    for lane in &report.lanes {
        out.push_str(&format!(
            "{} {}: {} since {} (rolling {}/{} = {:.1}%)\n",
            lane.repo,
            lane.lane,
            lane.level,
            lane.last_transition.as_deref().unwrap_or("start"),
            lane.rolling_window.escapes,
            lane.rolling_window.observations,
            lane.rolling_window.rate * 100.0
        ));
        out.push_str(&lane_detail(lane));
    }
    out.push_str(&meta_lines(report));
    out.push_str(&health_line(&report.main_health));
    out
}

/// META rate per (repo × lane), surfaced read-only (never thresholded).
fn meta_lines(report: &StatusReport) -> String {
    let mut out = String::new();
    for key in &report.meta.per_repo_lane {
        let figure = key
            .meta_rate
            .map(|rate| format!("{:.1}%", rate * 100.0))
            .unwrap_or_else(|| "no reviews".to_string());
        out.push_str(&format!(
            "meta {}/{}: {}/{} reviews ({figure})\n",
            key.repo, key.lane, key.meta_findings, key.reviews
        ));
    }
    out
}

fn lane_detail(lane: &LaneStatus) -> String {
    let mut out = String::new();
    if let Some(threshold) = &lane.next_threshold {
        out.push_str(&format!(
            "  next {} needs {} outcomes since transition (have {}, escapes {})\n",
            threshold.to, threshold.needed, threshold.have, threshold.escapes
        ));
    }
    if let Some(pending) = &lane.pending {
        out.push_str(&format!("  pending {}: {}\n", pending.kind, pending.reason));
    }
    if let Some(record) = &lane.override_record {
        out.push_str(&format!(
            "  override: {} at {} by {}\n",
            record.level, record.at, record.by
        ));
    }
    out
}

fn health_line(summary: &HealthSummary) -> String {
    let mut out = format!(
        "main-health: {} observations, newest {}, red-since {}\n",
        summary.observations,
        summary.newest.as_deref().unwrap_or("none"),
        summary.red_since.as_deref().unwrap_or("none")
    );
    if let Some(warning) = &summary.warning {
        out.push_str(&format!("  warning: {warning}\n"));
    }
    out
}
