//! Purpose: the escape-rate aggregate and the bd-export reader (wai-vqd8.8,
//! EGRP G8) — escapes are bugs with `escaped_from` → a closed ticket,
//! attributed to that ticket's (repo × lane).
//! Responsibilities: fold `escape_recorded` events into per-(repo × lane)
//! observations, escapes, escape rate over a stated window (default: last 50
//! ticket outcomes, always stated), human-found share, and unknown-provenance
//! buckets; parse `.beads/issues.jsonl` (the same cheap read gates_skips
//! uses, no bd subprocess) into normalized pending events where values
//! outside the enums and missing provenance become `unknown` / `missing`
//! buckets that are retained and stay in the denominator, never dropped.
//! Rationale: escape attribution is the denominator of trust, so provenance
//! gaps must stay visible as buckets rather than vanish, and a source ticket
//! that is not yet closed is no escape yet — the attribution simply waits.

use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::store::{EscapePayload, EscapedFrom, Event, FoundBy, Payload, PendingEvent};

/// One repo × lane escape bucket: every figure carries its sample size.
#[derive(Debug, Serialize)]
pub(crate) struct EscapeReport {
    pub(crate) window: usize,
    pub(crate) per_repo_lane: Vec<EscapeKeyReport>,
}

#[derive(Debug, Serialize)]
pub(crate) struct EscapeKeyReport {
    pub(crate) repo: String,
    pub(crate) lane: String,
    /// Every escape_recorded event in the window: escapes and unknown- or
    /// missing-provenance records and clean closed-ticket outcomes alike.
    pub(crate) observations: usize,
    pub(crate) escapes: usize,
    pub(crate) escape_rate: f64,
    pub(crate) human_found: usize,
    /// `found_by: human` share over recorded escapes (unknown found_by stays
    /// in that denominator); `None` when the window has no escape records.
    pub(crate) human_found_share: Option<f64>,
    pub(crate) unknown_provenance: UnknownProvenance,
}

/// Unknown-provenance buckets and their shares over the window observations.
#[derive(Debug, Serialize)]
pub(crate) struct UnknownProvenance {
    pub(crate) escaped_from_unknown: usize,
    pub(crate) missing_provenance: usize,
    pub(crate) found_by_unknown: usize,
    pub(crate) escaped_from_unknown_share: f64,
    pub(crate) found_by_unknown_share: f64,
}

/// Filter parameterization of the pure fold (add-autonomy-levels design
/// coordination note): events strictly after a transition instant and/or
/// frozen-scenario escapes only. No JSON-contract change.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct EscapeFilter {
    /// Keep events stamped strictly after this instant (the level's last
    /// transition; `None` = store start).
    pub(crate) after: Option<DateTime<Utc>>,
    /// Keep only `escape_recorded` events with `frozen_scenario: true` —
    /// positive evidence; an absent flag never trips the breaker.
    pub(crate) frozen_only: bool,
}

impl EscapeFilter {
    fn keeps(&self, event: &Event) -> bool {
        let in_window = self
            .after
            .is_none_or(|after| event_ts(event).is_some_and(|ts| ts > after));
        in_window && (!self.frozen_only || is_frozen_escape(event))
    }
}

fn event_ts(event: &Event) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(&event.ts)
        .ok()
        .map(|ts| ts.with_timezone(&Utc))
}

fn is_frozen_escape(event: &Event) -> bool {
    matches!(
        super::store::payload_of(event),
        Ok(Payload::EscapeRecorded(payload)) if payload.frozen_scenario == Some(true)
    )
}

/// The same fold over only the events that survive `filter` — with the
/// default filter it is the plain last-`window` fold (`wai pipeline
/// metrics`, autonomy levels' since-transition windows and frozen-scenario
/// breakers).
pub(crate) fn escape_fold_filtered(
    events: &[Event],
    window: usize,
    filter: &EscapeFilter,
) -> EscapeReport {
    let mut per_key: BTreeMap<(String, String), Vec<EscapePayload>> = BTreeMap::new();
    for event in events.iter().filter(|event| filter.keeps(event)) {
        let Ok(Payload::EscapeRecorded(payload)) = super::store::payload_of(event) else {
            continue;
        };
        let key = (
            event.repo.clone().unwrap_or_else(unknown),
            event.lane.clone().unwrap_or_else(unknown),
        );
        per_key.entry(key).or_default().push(payload);
    }
    let per_repo_lane = per_key
        .into_iter()
        .map(|((repo, lane), payloads)| key_report(repo, lane, &payloads, window))
        .collect();
    EscapeReport {
        window,
        per_repo_lane,
    }
}

fn key_report(
    repo: String,
    lane: String,
    payloads: &[EscapePayload],
    window: usize,
) -> EscapeKeyReport {
    let tail = if payloads.len() > window {
        &payloads[payloads.len() - window..]
    } else {
        payloads
    };
    let observations = tail.len();
    let escapes = tail
        .iter()
        .filter(|p| matches!(p.escaped_from, EscapedFrom::Ticket(_)))
        .count();
    let escape_observations = tail
        .iter()
        .filter(|p| !matches!(p.escaped_from, EscapedFrom::None))
        .count();
    let human_found = tail
        .iter()
        .filter(|p| p.found_by == Some(FoundBy::Human))
        .count();
    let escaped_from_unknown = tail
        .iter()
        .filter(|p| matches!(p.escaped_from, EscapedFrom::Unknown))
        .count();
    let missing_provenance = tail
        .iter()
        .filter(|p| matches!(p.escaped_from, EscapedFrom::Missing))
        .count();
    let found_by_unknown = tail
        .iter()
        .filter(|p| p.found_by == Some(FoundBy::Unknown))
        .count();
    EscapeKeyReport {
        repo,
        lane,
        observations,
        escapes,
        escape_rate: f64::from(escapes as u32) / f64::from(observations as u32),
        human_found,
        human_found_share: (escape_observations > 0)
            .then_some(f64::from(human_found as u32) / f64::from(escape_observations as u32)),
        unknown_provenance: UnknownProvenance {
            escaped_from_unknown,
            missing_provenance,
            found_by_unknown,
            escaped_from_unknown_share: share(escaped_from_unknown, observations),
            found_by_unknown_share: share(found_by_unknown, observations),
        },
    }
}

fn share(count: usize, observations: usize) -> f64 {
    if observations == 0 {
        0.0
    } else {
        count as f64 / observations as f64
    }
}

fn unknown() -> String {
    "unknown".to_string()
}

/// One parsed export issue: the fields the reader needs.
struct ExportIssue {
    id: String,
    closed: bool,
    bug: bool,
    escaped_from: EscapedFrom,
    found_by: Option<FoundBy>,
    repo: Option<String>,
    lane: Option<String>,
}

/// The parsed export as lookup sets: every known id, the closed subset, and
/// id → issue attribution.
struct ExportIndex<'a> {
    known: HashSet<&'a str>,
    closed: HashSet<&'a str>,
    by_id: BTreeMap<&'a str, &'a ExportIssue>,
}

impl<'a> ExportIndex<'a> {
    fn new(issues: &'a [ExportIssue]) -> Self {
        Self {
            known: issues.iter().map(|i| i.id.as_str()).collect(),
            closed: issues
                .iter()
                .filter(|i| i.closed)
                .map(|i| i.id.as_str())
                .collect(),
            by_id: issues.iter().map(|i| (i.id.as_str(), i)).collect(),
        }
    }
}

/// Parse the beads export into pending `escape_recorded` events.
///
/// Every closed work ticket (any type except `bug`) yields the clean
/// outcome (`escaped_from: none`); a bug with escape provenance is
/// attributed to the closed source ticket's (repo × lane). Closed bugs are
/// represented only through escape provenance: counting a closed bug also
/// as a denominator outcome would double-represent every escaped bug (its
/// escape observation plus a ticket outcome). Bugs whose source is
/// explicitly `none` are not escapes; a source present but not closed is
/// not an escape yet; an unresolvable source or an absent field lands in
/// the unknown / missing buckets at the unknown repo × lane key.
pub(crate) fn export_events(export: &str, export_sha256: &str) -> Vec<PendingEvent> {
    let issues: Vec<ExportIssue> = export.lines().filter_map(parse_issue).collect();
    let index = ExportIndex::new(&issues);
    let mut events = Vec::new();
    for issue in &issues {
        if issue.closed && !issue.bug {
            events.push(outcome_event(issue, export_sha256));
        }
        if let Some(event) = escape_event(issue, &index, export_sha256) {
            events.push(event);
        }
    }
    events
}

/// Dedupe keys of already-recorded escape observations: (ticket, export
/// hash) — re-reading the same export writes nothing new.
pub(crate) fn escape_dedupe_keys(events: &[Event]) -> HashSet<(String, Option<String>)> {
    events
        .iter()
        .filter_map(|e| {
            let Ok(Payload::EscapeRecorded(p)) = super::store::payload_of(e) else {
                return None;
            };
            Some((p.ticket, p.export_sha256))
        })
        .collect()
}

fn parse_issue(line: &str) -> Option<ExportIssue> {
    let value: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let id = value.get("id")?.as_str()?.to_string();
    let closed = value.get("status").and_then(|v| v.as_str()) == Some("closed");
    let bug = value.get("issue_type").and_then(|v| v.as_str()) == Some("bug");
    let escaped_from = match value.get("escaped_from") {
        Some(serde_json::Value::String(raw)) => match raw.as_str() {
            "none" => EscapedFrom::None,
            other => EscapedFrom::Ticket(other.to_string()),
        },
        _ => EscapedFrom::Missing,
    };
    let found_by = value
        .get("found_by")
        .and_then(|v| v.as_str())
        .map(FoundBy::of);
    Some(ExportIssue {
        repo: repo_of(&id),
        lane: lane_of(&value),
        id,
        closed,
        bug,
        escaped_from,
        found_by,
    })
}

/// The escape event for one bug: attributed to the closed source ticket's
/// (repo × lane); `unknown` when the source id is absent from the export,
/// `missing` when the field was absent; `None` when there is no escape to
/// record (explicit `none`, a self-reference, or a known-but-open source).
fn escape_event(
    issue: &ExportIssue,
    index: &ExportIndex<'_>,
    export_sha256: &str,
) -> Option<PendingEvent> {
    if !issue.bug || matches!(issue.escaped_from, EscapedFrom::None) {
        return None;
    }
    let EscapedFrom::Ticket(source) = &issue.escaped_from else {
        return Some(unknown_source_event(
            issue,
            EscapedFrom::Missing,
            export_sha256,
        ));
    };
    if source == &issue.id {
        return None;
    }
    if !index.closed.contains(source.as_str()) {
        if !index.known.contains(source.as_str()) {
            return Some(unknown_source_event(
                issue,
                EscapedFrom::Unknown,
                export_sha256,
            ));
        }
        return None;
    }
    let source_issue = index.by_id.get(source.as_str())?;
    Some(PendingEvent {
        writer: "metrics::refresh".to_string(),
        run_id: None,
        repo: source_issue.repo.clone(),
        lane: source_issue.lane.clone(),
        payload: Payload::EscapeRecorded(EscapePayload {
            ticket: issue.id.clone(),
            escaped_from: EscapedFrom::Ticket(source.clone()),
            found_by: Some(issue.found_by.unwrap_or(FoundBy::Unknown)),
            frozen_scenario: None,
            export_sha256: Some(export_sha256.to_string()),
        }),
    })
}

fn unknown_source_event(
    issue: &ExportIssue,
    escaped_from: EscapedFrom,
    export_sha256: &str,
) -> PendingEvent {
    PendingEvent {
        writer: "metrics::refresh".to_string(),
        run_id: None,
        repo: None,
        lane: None,
        payload: Payload::EscapeRecorded(EscapePayload {
            ticket: issue.id.clone(),
            escaped_from,
            found_by: Some(issue.found_by.unwrap_or(FoundBy::Unknown)),
            frozen_scenario: None,
            export_sha256: Some(export_sha256.to_string()),
        }),
    }
}

fn outcome_event(issue: &ExportIssue, export_sha256: &str) -> PendingEvent {
    PendingEvent {
        writer: "metrics::refresh".to_string(),
        run_id: None,
        repo: issue.repo.clone(),
        lane: issue.lane.clone(),
        payload: Payload::EscapeRecorded(EscapePayload {
            ticket: issue.id.clone(),
            escaped_from: EscapedFrom::None,
            found_by: None,
            frozen_scenario: None,
            export_sha256: Some(export_sha256.to_string()),
        }),
    }
}

/// Repo key of a bd id: the prefix before the first dash (bd's per-repo id
/// prefix, e.g. `wai-vqd8.8` → `wai`).
fn repo_of(id: &str) -> Option<String> {
    let prefix = id.split('-').next()?;
    (!prefix.is_empty()).then(|| prefix.to_string())
}

/// Lane key from the issue's `metadata` object; the field is genuinely
/// absent in older exports, and `metadata` may be a plain string.
fn lane_of(value: &serde_json::Value) -> Option<String> {
    value
        .get("metadata")?
        .as_object()?
        .get("lane")?
        .as_str()
        .map(str::to_string)
}
