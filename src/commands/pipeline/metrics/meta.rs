//! Purpose: the META rate aggregate and the severity-audit sidecar ingest
//! (wai-vqd8.17, EGRP G8/Q11).
//! Responsibilities: fold META findings — canary misses from `canary_outcome`
//! events plus confirmed downgrades from `meta_finding` events — per
//! reviewer_model and per (repo × lane), the denominator being distinct
//! reviewed runs; ingest the severity-audit sidecar ledgers
//! (`.wai/pipeline-runs/severity-audit/<run>.json`, `SeverityMetaFlag`) into
//! `meta_finding` events idempotently per (run, finding), attributing the
//! reviewer model from the run's review-lane checkpoint tie, else "default".
//! Rationale: confirmed downgrades live in run-scoped sidecars written by
//! the audit path (wai-vqd8.22), so refresh moves that evidence into the
//! hash-chained store where it is counted exactly once; canary misses are
//! counted from canary_outcome events, never from `canary_miss` meta
//! findings, so wiring the audit-path writer later cannot double count.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::store::{CanaryVerdict, Event, MetaSource, Payload, PendingEvent};

/// One META bucket: findings over reviews, with both sample sizes stated.
#[derive(Debug, Serialize)]
pub(crate) struct MetaReport {
    pub(crate) per_model: Vec<MetaModelReport>,
    pub(crate) per_repo_lane: Vec<MetaKeyReport>,
}

#[derive(Debug, Serialize)]
pub(crate) struct MetaModelReport {
    pub(crate) reviewer_model: String,
    pub(crate) meta_findings: usize,
    pub(crate) reviews: usize,
    pub(crate) meta_rate: Option<f64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct MetaKeyReport {
    pub(crate) repo: String,
    pub(crate) lane: String,
    pub(crate) meta_findings: usize,
    pub(crate) reviews: usize,
    pub(crate) meta_rate: Option<f64>,
}

#[derive(Default)]
struct MetaAcc {
    findings: usize,
    runs: BTreeSet<String>,
    unattributed_reviews: usize,
}

impl MetaAcc {
    fn record_review(&mut self, run_id: Option<&String>) {
        match run_id {
            Some(run) => {
                self.runs.insert(run.clone());
            }
            None => self.unattributed_reviews += 1,
        }
    }

    fn reviews(&self) -> usize {
        self.runs.len() + self.unattributed_reviews
    }

    fn rate(&self) -> Option<f64> {
        let reviews = self.reviews();
        (reviews > 0).then_some(self.findings as f64 / reviews as f64)
    }
}

/// One event's META contribution to the per-model and per-key buckets.
///
/// Canary misses are counted from canary_outcome events; a `canary_miss`
/// meta_finding is accepted by the store but not folded here, so wiring the
/// audit-path writer later cannot double count.
struct MetaDecision {
    model: String,
    finding: bool,
    review: bool,
}

fn decision_of(event: &Event) -> Option<MetaDecision> {
    match super::store::payload_of(event) {
        Ok(Payload::CanaryOutcome(outcome)) => Some(MetaDecision {
            finding: outcome.verdict == CanaryVerdict::Miss,
            review: true,
            model: outcome.reviewer_model,
        }),
        Ok(Payload::MetaFinding(meta)) => {
            let downgraded = meta.source == MetaSource::ConfirmedDowngrade;
            Some(MetaDecision {
                finding: downgraded,
                review: downgraded,
                model: meta.reviewer_model,
            })
        }
        _ => None,
    }
}

/// The (repo × lane) bucket of an event; a missing side is genuinely
/// unknown and lands on the unknown side of that key.
fn key_of(event: &Event) -> (String, String) {
    (
        event.repo.clone().unwrap_or_else(|| "unknown".to_string()),
        event.lane.clone().unwrap_or_else(|| "unknown".to_string()),
    )
}

fn bump(acc: &mut MetaAcc, decision: &MetaDecision, run_id: Option<&String>) {
    if decision.finding {
        acc.findings += 1;
    }
    if decision.review {
        acc.record_review(run_id);
    }
}

/// Fold META findings per reviewer_model and per (repo × lane) over all
/// events (no window: the design states a window only for the escape rate).
pub(crate) fn meta_fold(events: &[Event]) -> MetaReport {
    let mut per_model: BTreeMap<String, MetaAcc> = BTreeMap::new();
    let mut per_key: BTreeMap<(String, String), MetaAcc> = BTreeMap::new();
    for event in events {
        let Some(decision) = decision_of(event) else {
            continue;
        };
        let key = key_of(event);
        let run_id = event.run_id.as_ref();
        let model = decision.model.clone();
        bump(per_model.entry(model).or_default(), &decision, run_id);
        bump(per_key.entry(key).or_default(), &decision, run_id);
    }
    MetaReport {
        per_model: per_model
            .into_iter()
            .map(|(reviewer_model, acc)| MetaModelReport {
                meta_rate: acc.rate(),
                meta_findings: acc.findings,
                reviews: acc.reviews(),
                reviewer_model,
            })
            .collect(),
        per_repo_lane: per_key
            .into_iter()
            .map(|((repo, lane), acc)| MetaKeyReport {
                meta_rate: acc.rate(),
                meta_findings: acc.findings,
                reviews: acc.reviews(),
                repo,
                lane,
            })
            .collect(),
    }
}

/// Collect pending confirmed-downgrade events from the sidecar ledgers.
///
/// Each ledger `SeverityMetaFlag` becomes one `meta_finding` event unless
/// the store already recorded it: dedupe is (run id, finding ref), so
/// re-running refresh never duplicates.
pub(crate) struct LedgerIngest {
    pub(crate) events: Vec<PendingEvent>,
    /// Flags already in the store (deduped away).
    pub(crate) skipped: usize,
}

pub(crate) fn ledger_events(
    project_root: &std::path::Path,
    existing: &[Event],
) -> miette::Result<LedgerIngest> {
    let recorded: BTreeSet<(String, String)> = existing
        .iter()
        .filter_map(|e| {
            let Ok(Payload::MetaFinding(meta)) = super::store::payload_of(e) else {
                return None;
            };
            if meta.source != MetaSource::ConfirmedDowngrade {
                return None;
            }
            let run_id = e.run_id.clone()?;
            Some((run_id, meta.finding_ref))
        })
        .collect();
    let dir = crate::config::wai_dir(project_root)
        .join("pipeline-runs")
        .join("severity-audit");
    let mut ingest = LedgerIngest {
        events: Vec::new(),
        skipped: 0,
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(ingest);
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        ingest_ledger(project_root, &path, &recorded, &mut ingest);
    }
    Ok(ingest)
}

/// Ingest one ledger file; an unreadable or foreign JSON file is skipped —
/// the sidecar dir is wai-owned but a partial write must not fail refresh.
fn ingest_ledger(
    project_root: &std::path::Path,
    path: &std::path::Path,
    recorded: &BTreeSet<(String, String)>,
    ingest: &mut LedgerIngest,
) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(ledger) =
        serde_json::from_str::<super::super::severity_audit::SeverityAuditLedger>(&text)
    else {
        return;
    };
    let model = review_model_for_run(project_root, &ledger.run_id);
    for meta in &ledger.metas {
        let key = (ledger.run_id.clone(), meta.finding_id.clone());
        if recorded.contains(&key) {
            ingest.skipped += 1;
            continue;
        }
        ingest.events.push(PendingEvent {
            writer: "metrics::refresh".to_string(),
            run_id: Some(ledger.run_id.clone()),
            repo: None,
            lane: Some("review".to_string()),
            payload: Payload::MetaFinding(super::store::MetaFindingPayload {
                source: MetaSource::ConfirmedDowngrade,
                reviewer_model: model.clone(),
                finding_ref: meta.finding_id.clone(),
            }),
        });
    }
}

/// Reviewer model provenance for a run: the run-tied review-lane
/// checkpoint's `tie.model` (wai-vqd8.27), else "default" — the same
/// fallback the canary gate uses for unstamped spawns.
fn review_model_for_run(project_root: &std::path::Path, run_id: &str) -> String {
    crate::commands::pipeline::gates_distinct_tester::run_tied_checkpoints(project_root, run_id)
        .iter()
        .find(|(_, cp)| cp.tie.lane.as_deref() == Some("review"))
        .and_then(|(_, cp)| cp.tie.model.clone())
        .unwrap_or_else(|| "default".to_string())
}
