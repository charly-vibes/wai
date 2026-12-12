//! Purpose: the ship-time audit sampler and verdict recorder (wai-vqd8.11,
//! wai-vqd8.20, EGRP Q1/Q7) — when a pipeline's ship step completes, one
//! unpredictable audit decision per shipped ticket at the (repo × lane)
//! level rate, recorded in the metrics store, and the human's verdict on a
//! sampled ticket recorded as an `audit_sample` event.
//! Responsibilities: the pinned level-rate table (L0 20% → L1 10% → L2 5%,
//! every lane at L0 until the levels state of wai-vqd8.10 lands), the OS
//! CSPRNG draw source (getrandom — no readable seed, no deterministic
//! schedule, no seed file ever written), the exact-bounds Bernoulli draw,
//! one `audit_draw` event per shipped ticket plus one `audit_batch` totals
//! record per ship, appended through the store's single chokepoint; and
//! the `wai audit verdict` command — verdicts apply only to sampled
//! tickets, `good` records the event, `escaped` records it and files the
//! bd bug through the escalation path (found_by: human, escaped_from:
//! ticket, de-duplicated by fingerprint). Sampling failure never blocks a
//! ship (the caller warns).
//! Rationale: the human's remaining ship-time duty is a random audit (Q7),
//! and unpredictability is the control against gaming — so the decision is
//! drawn from OS entropy at draw time, and the recorded events, not the
//! sampler, are what the digest (wai-vqd8.19) and verdict handling
//! (wai-vqd8.20) consume.

use std::path::Path;

use miette::{Result, bail, miette};

use crate::cli::AuditCommands;
use crate::commands::pipeline::metrics::store::{
    self, AppendError, AuditBatchPayload, AuditDrawPayload, AuditSamplePayload, AuditVerdict,
    Payload, PendingEvent,
};
use crate::commands::pipeline::model::PipelineRun;
use crate::commands::pipeline::orchestration::{BdCli, BdRunner, Escalation, Filing, escalate};

/// Audit rate per autonomy level, indexed L0..L2 (EGRP Q7 pinned constants).
const LEVEL_RATES: [f64; 3] = [0.20, 0.10, 0.05];

/// Ship lane recorded until the levels state (wai-vqd8.10) tracks run
/// lanes — re-pointed at the levels lookup together with [`level_rate`].
const DEFAULT_SHIP_LANE: &str = "afk";

/// Step ids whose completion ships the run's ticket.
const SHIP_STEP_IDS: [&str; 2] = ["ship-close", "ship"];

/// Dotted wai code-path id stamped as the events' writer.
const WRITER: &str = "pipeline::audit";

/// Sampler id stamped on `audit_sample` verdicts: the ship-time sampler
/// that drew the audited ticket.
const SAMPLER: &str = "pipeline::audit";

/// Finding kind stamped on escape tickets filed from audit verdicts; the
/// fingerprint (repo + kind + ticket) de-duplicates repeat filings.
const ESCAPE_KIND: &str = "audit-escape";

/// One shipped ticket's audit draw, scoped to a run's ship.
struct ShipDraw<'a> {
    project_root: &'a Path,
    run_id: &'a str,
    ticket: &'a str,
    repo: &'a str,
}

/// OS CSPRNG draw source: every caller draws its own 64-bit word from the
/// operating system entropy pool — no deterministic schedule and no seed an
/// agent can read beforehand (wai-vqd8.11 anti-goal).
pub(crate) trait Random {
    fn next_u64(&mut self) -> u64;
}

/// The OS entropy source behind [`Random`]; failing here is fatal to the
/// process by design — a predictable fallback draw would be worse than a
/// crash.
struct OsRandom;

impl Random for OsRandom {
    fn next_u64(&mut self) -> u64 {
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes).expect("OS CSPRNG unavailable");
        u64::from_ne_bytes(bytes)
    }
}

/// Unpredictable single draw: sampled iff the uniform word lands under
/// `rate · 2^64`, exact at the bounds (rate 0 never, rate 1 always).
pub(crate) fn draw(rate: f64, rng: &mut dyn Random) -> bool {
    let threshold = (rate * 2f64.powi(64)) as u128;
    (rng.next_u64() as u128) < threshold
}

/// Current autonomy level for a (repo × lane): L0 until the levels state
/// (wai-vqd8.10) lands — every lane sits at L0 by the transition rules.
fn autonomy_level(repo: &str, lane: &str) -> usize {
    let _ = (repo, lane);
    0
}

/// Audit rate for a (repo × lane) at its current level (EGRP Q7): L0 20% →
/// L1 10% → L2 5%. Local pinned table; re-pointed at levels.rs (wai-vqd8.10)
/// when it lands.
pub(crate) fn level_rate(repo: &str, lane: &str) -> f64 {
    LEVEL_RATES[autonomy_level(repo, lane)]
}

/// The repo slug of a project root — the levels naming of a repository.
fn repo_slug(project_root: &Path) -> String {
    project_root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Record the audit draw for one ship: one `audit_draw` for the shipped
/// ticket plus the `audit_batch` totals, both through the chokepoint. The
/// rate and rng are parameters so tests can pin bounds deterministically.
pub(crate) fn record_ship_with(
    project_root: &Path,
    run: &PipelineRun,
    rate: f64,
    rng: &mut dyn Random,
) -> Result<usize, AppendError> {
    let repo = repo_slug(project_root);
    let ship = ShipDraw {
        project_root,
        run_id: &run.run_id,
        ticket: &run.topic,
        repo: &repo,
    };
    let sampled = usize::from(draw(rate, rng));
    append_draw(&ship, sampled == 1)?;
    append_batch(&ship, 1, sampled)?;
    Ok(sampled)
}

/// Draw and record the audit decisions when a run's ship step completes;
/// a no-op for non-ship steps and epic parent runs (their shipped tickets
/// are the child runs'). Sampling failure returns — the ship continues.
pub(crate) fn record_ship_completion(
    project_root: &Path,
    run: &PipelineRun,
    step_id: &str,
) -> Result<(), String> {
    if !SHIP_STEP_IDS.contains(&step_id) || !run.child_issues.is_empty() {
        return Ok(());
    }
    let rate = level_rate(&repo_slug(project_root), DEFAULT_SHIP_LANE);
    record_ship_with(project_root, run, rate, &mut OsRandom)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Append the shipped ticket's audit decision.
fn append_draw(ship: &ShipDraw, sampled: bool) -> Result<(), AppendError> {
    let level = autonomy_level(ship.repo, DEFAULT_SHIP_LANE);
    store::append(
        ship.project_root,
        PendingEvent {
            writer: WRITER.to_string(),
            run_id: Some(ship.run_id.to_string()),
            repo: Some(ship.repo.to_string()),
            lane: Some(DEFAULT_SHIP_LANE.to_string()),
            payload: Payload::AuditDraw(AuditDrawPayload {
                ticket: ship.ticket.to_string(),
                level: format!("L{level}"),
                sampled,
            }),
        },
    )
}

/// Append the per-ship batch totals.
fn append_batch(ship: &ShipDraw, total: usize, sampled: usize) -> Result<(), AppendError> {
    store::append(
        ship.project_root,
        PendingEvent {
            writer: WRITER.to_string(),
            run_id: Some(ship.run_id.to_string()),
            repo: Some(ship.repo.to_string()),
            lane: Some(DEFAULT_SHIP_LANE.to_string()),
            payload: Payload::AuditBatch(AuditBatchPayload { total, sampled }),
        },
    )
}

// ─── verdicts (wai-vqd8.20) ──────────────────────────────────────────────────

/// One verdict invocation, bundled so parameter lists stay small.
pub(crate) struct VerdictCall<'a> {
    pub(crate) project_root: &'a Path,
    pub(crate) ticket: &'a str,
    pub(crate) verdict: AuditVerdict,
    pub(crate) note: Option<&'a str>,
}

/// The sampled draw a verdict attaches to: the draw's level and the
/// (repo × lane) envelope of its `audit_draw` event.
struct DrawRef {
    level: String,
    repo: String,
    lane: String,
}

/// `wai audit verdict`: record the human verdict on a sampled ticket.
pub fn run_audit(cmd: AuditCommands) -> Result<()> {
    match cmd {
        AuditCommands::Verdict {
            ticket,
            verdict,
            note,
        } => cmd_verdict(&ticket, &verdict, note.as_deref()),
    }
}

/// Record `ticket`'s verdict; `escaped` also files the bd bug. The bd
/// runner is a parameter so tests record instead of spawning the CLI.
pub(crate) fn record_verdict_with(call: &VerdictCall, bd: &dyn BdRunner) -> Result<()> {
    let draw = sampled_draw(call.project_root, call.ticket)?.ok_or_else(|| {
        miette!(
            "ticket {} is not in the audit sample: no sampled audit_draw \
             event was recorded; verdicts apply only to sampled tickets",
            call.ticket
        )
    })?;
    append_verdict(call, &draw)?;
    match call.verdict {
        AuditVerdict::Good => println!("recorded good verdict for {}", call.ticket),
        AuditVerdict::Escaped => {
            let filing = escalate(call.project_root, &escape(call, &draw), bd)?;
            report_filing(call.ticket, &filing);
        }
    }
    Ok(())
}

fn cmd_verdict(ticket: &str, raw_verdict: &str, note: Option<&str>) -> Result<()> {
    let project_root = crate::commands::require_project()?;
    let call = VerdictCall {
        project_root: &project_root,
        ticket,
        verdict: parse_verdict(raw_verdict)?,
        note,
    };
    record_verdict_with(&call, &BdCli)
}

/// Parse the CLI verdict word into the store's verdict enum.
fn parse_verdict(raw: &str) -> Result<AuditVerdict> {
    match raw.trim() {
        "good" => Ok(AuditVerdict::Good),
        "escaped" => Ok(AuditVerdict::Escaped),
        other => {
            bail!("unknown verdict {other:?}: expected good|escaped");
        }
    }
}

/// Latest sampled `audit_draw` for `ticket`, if the sampler drew it.
fn sampled_draw(project_root: &Path, ticket: &str) -> Result<Option<DrawRef>> {
    let mut latest = None;
    for event in store::load_events(project_root)? {
        let payload = store::payload_of(&event).map_err(|e| miette!("{e}"))?;
        if let Payload::AuditDraw(draw) = payload
            && draw.sampled
            && draw.ticket == ticket
        {
            latest = Some(DrawRef {
                level: draw.level,
                repo: event.repo.unwrap_or_default(),
                lane: event.lane.unwrap_or_default(),
            });
        }
    }
    Ok(latest)
}

/// Append the human's verdict as an `audit_sample` event through the
/// chokepoint: ticket, verdict, note in the payload, `at` on the envelope.
fn append_verdict(call: &VerdictCall, draw: &DrawRef) -> Result<(), AppendError> {
    store::append(
        call.project_root,
        PendingEvent {
            writer: WRITER.to_string(),
            run_id: None,
            repo: Some(draw.repo.clone()),
            lane: Some(draw.lane.clone()),
            payload: Payload::AuditSample(AuditSamplePayload {
                ticket: call.ticket.to_string(),
                verdict: call.verdict,
                level: draw.level.clone(),
                sampler: SAMPLER.to_string(),
                note: call.note.map(str::to_string),
            }),
        },
    )
}

/// The bd escalation for an escaped verdict: human-found, linked to the
/// audited ticket, de-duplicated per ticket by fingerprint.
fn escape(call: &VerdictCall, draw: &DrawRef) -> Escalation {
    let mut body = vec![
        format!(
            "Human audit verdict on sampled ticket {}: escaped.",
            call.ticket
        ),
        format!(
            "Audited ticket: {} (level {}, lane {}).",
            call.ticket, draw.level, draw.lane
        ),
    ];
    if let Some(note) = call.note {
        body.push(format!("Note: {note}"));
    }
    Escalation {
        repo: draw.repo.clone(),
        kind: ESCAPE_KIND.to_string(),
        location: call.ticket.to_string(),
        title: format!("Audit escape: {} (human-found)", call.ticket),
        body_pieces: body,
        found_by: Some("human".to_string()),
        escaped_from: Some(call.ticket.to_string()),
    }
}

/// One line: what the escape filing did with the verdict.
fn report_filing(ticket: &str, filing: &Filing) {
    match filing {
        Filing::Created(id) => println!("recorded escaped verdict for {ticket}; filed {id}"),
        Filing::Noted(id) => {
            println!("recorded escaped verdict for {ticket}; noted on existing bug {id}")
        }
    }
}
