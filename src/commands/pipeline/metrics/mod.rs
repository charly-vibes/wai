//! Purpose: the Arbiter metrics read surface (wai-vqd8.28, EGRP G8) —
//! `wai pipeline metrics [--json]` and `wai pipeline metrics-refresh` over
//! the append-only event store at `.wai/metrics/events.jsonl`.
//! Responsibilities: assemble the typed report (escapes per (repo × lane)
//! with human-found share and unknown-provenance buckets, recall per
//! reviewer_model, META rate per model and per (repo × lane)) as a pure fold
//! over verified events — aggregates are never persisted; render the human
//! summary and the stable JSON contract with sample sizes behind every
//! figure; run refresh (bd-export escapes wai-vqd8.8 + severity-audit
//! confirmed downgrades wai-vqd8.17, both idempotent); expose `load_report`
//! as the typed accessor the autonomy-level evaluator (wai-vqd8.10)
//! consumes read-only — no gate wiring lives here.
//! Rationale: the openspec add-arbiter-metrics-store design derives
//! aggregates on read so the event chain stays the single source of truth,
//! and every figure states its sample size; an empty store is a valid
//! observation, not an error.

pub(crate) mod escapes;
pub(crate) mod meta;
pub(crate) mod recall;
pub(crate) mod store;

use std::path::Path;

use miette::{IntoDiagnostic, Result};
use serde::Serialize;

pub(crate) use escapes::{EscapeFilter, EscapeReport};
pub(crate) use meta::MetaReport;
pub(crate) use recall::RecallReport;

/// Default escape-rate window: last 50 ticket outcomes (EGRP Q7 thresholds
/// are defined over the last 50).
pub(crate) const DEFAULT_WINDOW: usize = 50;

/// The aggregate contract: the JSON shape the level evaluator and the
/// quality-ledger step consume programmatically.
#[derive(Debug, Serialize)]
pub(crate) struct MetricsReport {
    pub(crate) window: usize,
    pub(crate) escapes: EscapeReport,
    pub(crate) recall: RecallReport,
    pub(crate) meta: MetaReport,
}

/// Typed read-only accessor over the store for the level evaluator.
///
/// Verifies the chain, then folds the aggregates — the entry point for the
/// autonomy-level evaluator (wai-vqd8.10); no gate wiring lives here.
pub(crate) fn load_report(project_root: &Path, window: Option<usize>) -> Result<MetricsReport> {
    load_report_filtered(project_root, window, &EscapeFilter::default())
}

/// The same report over a filtered fold: since-transition windows and
/// frozen-scenario filters for the level evaluator (add-autonomy-levels
/// coordination note — a parameterization, no JSON-contract change).
pub(crate) fn load_report_filtered(
    project_root: &Path,
    window: Option<usize>,
    filter: &EscapeFilter,
) -> Result<MetricsReport> {
    let events = store::load_events(project_root)?;
    let window = window.unwrap_or(DEFAULT_WINDOW);
    Ok(MetricsReport {
        window,
        escapes: escapes::escape_fold_filtered(&events, window, filter),
        recall: recall::recall_fold(&events),
        meta: meta::meta_fold(&events),
    })
}

/// The machine-readable rendering (trailing newline for CLI use).
pub(crate) fn render_json(report: &MetricsReport) -> String {
    let mut rendered = serde_json::to_string_pretty(report).expect("report serializes");
    rendered.push('\n');
    rendered
}

/// The human summary: one line per figure, sample sizes always stated.
fn render_human(report: &MetricsReport) -> String {
    let mut out = String::new();
    out.push_str(&format!("metrics (window {}):\n", report.window));
    for key in &report.escapes.per_repo_lane {
        let rate = format!("{:.1}%", key.escape_rate * 100.0);
        out.push_str(&format!(
            "  escapes {}/{}: {}/{} ({rate})\n",
            key.repo, key.lane, key.escapes, key.observations
        ));
        if let Some(share) = key.human_found_share {
            out.push_str(&format!(
                "    human-found {} of escapes ({:.1}%)\n",
                key.human_found,
                share * 100.0
            ));
        }
        let u = &key.unknown_provenance;
        out.push_str(&format!(
            "    unknown provenance: escaped-from {} (missing {}), found-by {}\n",
            u.escaped_from_unknown, u.missing_provenance, u.found_by_unknown
        ));
    }
    for model in &report.recall.per_model {
        let figure = model
            .recall
            .map(|r| format!("{:.1}%", r * 100.0))
            .unwrap_or_else(|| "no samples".to_string());
        out.push_str(&format!(
            "  recall {}: {}/{} injected ({figure})\n",
            model.reviewer_model, model.hits, model.injected
        ));
    }
    for model in &report.meta.per_model {
        let figure = model
            .meta_rate
            .map(|r| format!("{:.1}%", r * 100.0))
            .unwrap_or_else(|| "no reviews".to_string());
        out.push_str(&format!(
            "  meta {}: {}/{} reviews ({figure})\n",
            model.reviewer_model, model.meta_findings, model.reviews
        ));
    }
    for key in &report.meta.per_repo_lane {
        let figure = key
            .meta_rate
            .map(|r| format!("{:.1}%", r * 100.0))
            .unwrap_or_else(|| "no reviews".to_string());
        out.push_str(&format!(
            "  meta {}/{}: {}/{} reviews ({figure})\n",
            key.repo, key.lane, key.meta_findings, key.reviews
        ));
    }
    out
}

/// `wai pipeline metrics [--json] [--window N]`: read-only aggregates over
/// the verified store; an absent or empty store yields zeroed aggregates.
pub fn cmd_metrics(json: bool, window: Option<usize>) -> Result<()> {
    let json = json || crate::context::current_context().json;
    let project_root = crate::commands::require_project()?;
    let report = load_report(&project_root, window)?;
    if json {
        print!("{}", render_json(&report));
    } else {
        print!("{}", render_human(&report));
    }
    Ok(())
}

/// What one refresh pass recorded and skipped, per evidence source.
#[derive(Debug, Default, Serialize)]
pub(crate) struct RefreshSummary {
    pub(crate) escapes_written: usize,
    pub(crate) escapes_skipped: usize,
    pub(crate) metas_written: usize,
    pub(crate) metas_skipped: usize,
    pub(crate) ledgers: usize,
}

/// Refresh the store from the two evidence sources.
///
/// Sources: the beads export (escape observations + clean closed-ticket
/// outcomes) and the severity-audit sidecar ledgers (confirmed downgrades).
/// Idempotent per evidence item.
pub(crate) fn refresh_in_project(project_root: &Path) -> Result<RefreshSummary> {
    let existing = store::load_events(project_root)?;
    let mut summary = refresh_escapes(project_root, &existing)?;
    let ingest = meta::ledger_events(project_root, &existing)?;
    summary.ledgers = ledger_count(project_root);
    summary.metas_skipped = ingest.skipped;
    summary.metas_written = ingest.events.len();
    for event in ingest.events {
        store::append(project_root, event).map_err(|e| miette::miette!("{e}"))?;
    }
    Ok(summary)
}

fn refresh_escapes(project_root: &Path, existing: &[store::Event]) -> Result<RefreshSummary> {
    let mut summary = RefreshSummary::default();
    let export_path = project_root.join(".beads/issues.jsonl");
    if !export_path.exists() {
        return Ok(summary);
    }
    let export = std::fs::read_to_string(&export_path).into_diagnostic()?;
    let hash = export_hash(&export);
    let recorded = escapes::escape_dedupe_keys(existing);
    for event in escapes::export_events(&export, &hash) {
        let (ticket, export_sha) = match &event.payload {
            store::Payload::EscapeRecorded(payload) => {
                (payload.ticket.clone(), payload.export_sha256.clone())
            }
            _ => continue,
        };
        if recorded.contains(&(ticket, export_sha)) {
            summary.escapes_skipped += 1;
            continue;
        }
        store::append(project_root, event).map_err(|e| miette::miette!("{e}"))?;
        summary.escapes_written += 1;
    }
    Ok(summary)
}

fn ledger_count(project_root: &Path) -> usize {
    std::fs::read_dir(
        crate::config::wai_dir(project_root)
            .join("pipeline-runs")
            .join("severity-audit"),
    )
    .map(|entries| entries.filter_map(|e| e.ok()).count())
    .unwrap_or(0)
}

/// Export content hash for dedupe keys (CRLF-normalized like artifact
/// hashes), so re-reading an unchanged export writes nothing.
fn export_hash(export: &str) -> String {
    use sha2::{Digest, Sha256};
    let normalized = export.replace("\r\n", "\n");
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// `wai pipeline metrics-refresh`: fold evidence into the store; agents
/// cannot append raw events — this is the only write verb, and it accepts
/// no event content.
pub fn cmd_metrics_refresh() -> Result<()> {
    let project_root = crate::commands::require_project()?;
    let summary = refresh_in_project(&project_root)?;
    println!(
        "metrics: {} escape observations recorded ({} already recorded), {} confirmed downgrades recorded ({} already recorded) from {} ledgers",
        summary.escapes_written,
        summary.escapes_skipped,
        summary.metas_written,
        summary.metas_skipped,
        summary.ledgers
    );
    Ok(())
}
