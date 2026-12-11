//! Purpose: the Arbiter severity audit at the verify step (wai-vqd8.22,
//! EGRP G3/Q11 interim) — wai, not the reviewer, samples the evaluated
//! review's findings and asks the typed severity question.
//! Responsibilities: draw the audit sample (every HIGH+ finding plus a 20%
//! draw of MEDIUM/LOW ranked by a hash of finding id + run id, so the drawn
//! set is independent of reviewer output ordering), ask each sampled finding
//! via the TypeSafe client (`typesafe::severity_question`, injectable for
//! tests), and persist a run-scoped ledger at
//! `.wai/pipeline-runs/severity-audit/<run-id>.json` recording audited ids,
//! META flags for verdicts that unseat the claimed rating (downgraded /
//! fabricated — counted by wai-vqd8.17), and a `DegradedFlag` (EGRP G9)
//! whenever TypeSafe is unavailable, so unaudited findings are never
//! silently passed. The review artifact is never rewritten: the original
//! rating stays on the finding, flagged pending re-rating. Observational:
//! the audit never blocks on its own.
//! Rationale: reviewer self-audit is gameable (issue-review ALIGN-001), so
//! the draw belongs to the Arbiter and keys on content, not position. The
//! ledger is a sidecar file rather than a `PipelineRun` field because gate
//! evaluation only holds a shared `&PipelineRun`, and `pipeline next`
//! rewrites the run yml from its in-memory copy after gate evaluation — a
//! run-yml write here would be clobbered; the sidecar mirrors the canary
//! and evidence-lock precedent for run-scoped state.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use super::findings::Finding;
use super::model::{DegradedFlag, PipelineRun, PipelineStep};
pub(crate) use super::typesafe::SeverityVerdict;
use super::typesafe::severity_question;

/// Fraction of MEDIUM/LOW findings drawn into the audit (EGRP G3 interim:
/// 20%).
const SAMPLE_NUMERATOR: usize = 20;
/// Denominator pairing with [`SAMPLE_NUMERATOR`].
const SAMPLE_DENOMINATOR: usize = 100;

/// META flag for one audited finding whose claimed rating did not stand.
///
/// The finding keeps its original severity; this flag marks it pending
/// re-rating (wai-vqd8.17 counts the flags).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SeverityMetaFlag {
    pub(crate) finding_id: String,
    pub(crate) confirmed: SeverityVerdict,
    pub(crate) at: String,
}

/// Run-scoped audit ledger persisted per verify-step evaluation.
///
/// Records what the Arbiter asked, what stood, what did not, and when
/// TypeSafe was unavailable.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct SeverityAuditLedger {
    pub(crate) run_id: String,
    /// TypeSafe could not answer (key absent, request error, non-2xx,
    /// unusable response, EGRP G9). Unaudited findings stay out of
    /// `audited` — never passed silently.
    #[serde(default)]
    pub(crate) degraded: Option<DegradedFlag>,
    /// META flags for downgraded / fabricated ratings (wai-vqd8.17).
    #[serde(default)]
    pub(crate) metas: Vec<SeverityMetaFlag>,
    /// Finding ids the audit actually asked and answered.
    #[serde(default)]
    pub(crate) audited: Vec<String>,
}

/// Injectable ask returning one verdict or the DEGRADED reason.
///
/// Production uses the TypeSafe client; tests stub the hop so no test
/// touches the network.
pub(crate) type AskFinding<'a> = &'a dyn Fn(&Finding) -> Result<SeverityVerdict, String>;

// ─── sampling ────────────────────────────────────────────────────────────────

/// FNV-1a hash of finding id + run id used as the draw key.
///
/// Deterministic per pair (same run redraws the same findings) and
/// independent of the order the reviewer emitted the findings in.
fn draw_key(finding_id: &str, run_id: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in finding_id.bytes().chain(run_id.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The Arbiter's audit sample as indices into `findings`.
///
/// Every HIGH+ finding is always in; MEDIUM/LOW are ranked by draw key with
/// ceil(20%) taken. Ranking by key — not filtering by position — makes the
/// drawn set identical under any reviewer ordering.
pub(crate) fn audit_sample(findings: &[Finding], run_id: &str) -> Vec<usize> {
    let mut ranked: Vec<(u64, usize)> = findings
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.severity.is_high_plus())
        .map(|(i, f)| (draw_key(&f.id, run_id), i))
        .collect();
    ranked.sort_by_key(|(key, _)| *key);
    let drawn = (ranked.len() * SAMPLE_NUMERATOR).div_ceil(SAMPLE_DENOMINATOR);
    ranked.truncate(drawn);
    let sample: std::collections::BTreeSet<usize> = ranked
        .into_iter()
        .map(|(_, i)| i)
        .chain(
            findings
                .iter()
                .enumerate()
                .filter(|(_, f)| f.severity.is_high_plus())
                .map(|(i, _)| i),
        )
        .collect();
    sample.into_iter().collect()
}

// ─── audit execution ─────────────────────────────────────────────────────────

/// The finding's declaration for the question: kind, cited location, and
/// status — the record's claim in the shape the contract expects.
fn declaration_of(finding: &Finding) -> String {
    format!(
        "{:?} claim at {}:{} ({:?})",
        finding.kind, finding.location.path, finding.location.line, finding.status
    )
}

/// Production ask through the TypeSafe client.
///
/// The Stage A mechanical pre-gate runs inside; any unavailability comes
/// back as the DEGRADED reason.
fn production_ask(finding: &Finding) -> Result<SeverityVerdict, String> {
    severity_question(
        &finding.id,
        &declaration_of(finding),
        &finding.severity.to_string(),
        &finding.evidence,
    )
    .map_err(|e| e.to_string())
}

/// Lowercase label matching the serde verdict encoding, for notes.
fn verdict_label(verdict: SeverityVerdict) -> &'static str {
    match verdict {
        SeverityVerdict::Confirmed => "confirmed",
        SeverityVerdict::Downgraded => "downgraded",
        SeverityVerdict::Fabricated => "fabricated",
    }
}

fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Audit one sampled finding into the ledger: confirmed severities are
/// recorded as audited; downgraded / fabricated verdicts additionally
/// record a META flag with the original rating left on the finding; an
/// ask failure degrades the ledger and leaves the finding unaudited.
fn audit_finding(finding: &Finding, ask: AskFinding<'_>, ledger: &mut SeverityAuditLedger) {
    match ask(finding) {
        Ok(SeverityVerdict::Confirmed) => {
            ledger.audited.push(finding.id.clone());
            println!(
                "    severity audit: finding '{}' — severity confirmed",
                finding.id
            );
        }
        Ok(verdict) => {
            ledger.audited.push(finding.id.clone());
            ledger.metas.push(SeverityMetaFlag {
                finding_id: finding.id.clone(),
                confirmed: verdict,
                at: now_rfc3339(),
            });
            println!(
                "    severity audit: finding '{}' — META {} (original rating kept, pending re-rating)",
                finding.id,
                verdict_label(verdict)
            );
        }
        Err(reason) => {
            let degraded = DegradedFlag {
                reason,
                at: now_rfc3339(),
            };
            if ledger.degraded.is_none() {
                println!(
                    "    severity audit: DEGRADED — {}; unaudited findings are never passed silently",
                    degraded.reason
                );
            }
            ledger.degraded.get_or_insert(degraded);
        }
    }
}

/// Audit the evaluated review with an injectable ask.
///
/// Tests stub the hop; the verify-step dispatch uses the TypeSafe client.
/// Draws the Arbiter sample, asks each sampled finding, persists the
/// ledger. Returns gate-visible failures — always empty: the audit is
/// observational.
pub(crate) fn audit_with(
    run: &PipelineRun,
    step: &PipelineStep,
    project_root: &Path,
    ask: AskFinding<'_>,
) -> Vec<String> {
    let findings = match evaluated_review_findings(run, step, project_root) {
        Some(findings) => findings,
        None => return Vec::new(),
    };
    let mut ledger = SeverityAuditLedger {
        run_id: run.run_id.clone(),
        ..Default::default()
    };
    for index in audit_sample(&findings, &run.run_id) {
        audit_finding(&findings[index], ask, &mut ledger);
    }
    write_ledger(project_root, &ledger);
    println!(
        "    severity audit: {} of {} findings audited ({} META)",
        ledger.audited.len(),
        findings.len(),
        ledger.metas.len(),
    );
    Vec::new()
}

/// The evaluated review's findings under the wai-vqd8.26 rule.
///
/// A review tagged with this step wins if one exists, else the latest
/// review of the run. No review, an empty findings list, or a malformed
/// block is a note and nothing to audit.
fn evaluated_review_findings(
    run: &PipelineRun,
    step: &PipelineStep,
    project_root: &Path,
) -> Option<Vec<Finding>> {
    let review = super::gates_review::latest_run_review(step, run, project_root)?;
    match super::findings::parse_findings(&review.body) {
        Ok(findings) if !findings.is_empty() => Some(findings),
        Ok(_) => {
            println!(
                "    note: severity audit (step '{}'): review '{}' lists no findings — nothing to audit",
                step.id, review.filename
            );
            None
        }
        Err(e) => {
            println!(
                "    note: review '{}' has a malformed egrp-findings block ({e}) — ignored.",
                review.filename
            );
            None
        }
    }
}

// ─── ledger persistence ──────────────────────────────────────────────────────

/// The run's ledger file, beside the run yml under `.wai/pipeline-runs/`.
fn ledger_path(project_root: &Path, run_id: &str) -> PathBuf {
    crate::config::wai_dir(project_root)
        .join("pipeline-runs")
        .join("severity-audit")
        .join(format!("{run_id}.json"))
}

/// Persist the ledger best-effort; a failure is a note, never a block.
fn write_ledger(project_root: &Path, ledger: &SeverityAuditLedger) {
    let path = ledger_path(project_root, &ledger.run_id);
    let note = |e: String| {
        println!(
            "    note: severity audit ledger for '{}' not written ({e})",
            ledger.run_id
        );
    };
    if let Some(dir) = path.parent()
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        note(e.to_string());
        return;
    }
    match serde_json::to_string_pretty(ledger) {
        Ok(json) => {
            if let Err(e) = std::fs::write(&path, json) {
                note(e.to_string());
            }
        }
        Err(e) => note(e.to_string()),
    }
}

/// The run's latest audit ledger, if one exists (wai-vqd8.17 counts META
/// flags from here).
/// Read back a run's audit ledger. Test-only for now — wai-vqd8.17 consumes
/// META flags from the ledger and un-gates this.
#[cfg(test)]
pub(crate) fn read_ledger(project_root: &Path, run_id: &str) -> Option<SeverityAuditLedger> {
    let text = std::fs::read_to_string(ledger_path(project_root, run_id)).ok()?;
    serde_json::from_str(&text).ok()
}

// ─── verify-step dispatch ────────────────────────────────────────────────────

/// Verify-step dispatch with the production TypeSafe client.
///
/// Key absent / request failure / unusable response degrade the ledger
/// (EGRP G9) — never silently skipped.
pub(super) fn audit_outcome(
    run: &PipelineRun,
    step: &PipelineStep,
    project_root: &Path,
) -> Vec<String> {
    audit_with(run, step, project_root, &production_ask)
}
