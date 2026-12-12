//! Purpose: unit tests for the ship-time audit sampler (wai-vqd8.11, EGRP
//! Q1/Q7) and the human verdict on a sampled ticket (wai-vqd8.20).
//! Responsibilities: pin the level-rate table bounds (rate 0 never samples,
//! rate 1 always samples, L0 pinned at 20%), the statistical match of the
//! drawn sample frequency to the level rate over many draws, the recorded
//! `audit_draw` event's fields (ticket, level, timestamp, repo × lane,
//! writer, run id), the per-ship `audit_batch` totals for sampled and
//! unsampled ships, the round-trip through the real validating append
//! chokepoint with hash-chain verification, and the absence of any seed-like
//! file after sampling; for verdicts, rejection of unsampled tickets (no
//! record, no bug), `good` recording the event only, `escaped` recording
//! the event and filing a bd bug with both provenance fields, duplicate
//! `escaped` verdicts appending a note instead of a duplicate bug
//! (fingerprint), and `--note` landing in the record.
//! Rationale: unpredictability is the sampler's contract (no deterministic
//! schedule, no readable seed), so bounds and a seeded test-local xorshift
//! stand in for the OS CSPRNG while every recorded observation is observed
//! through the same append chokepoint and verified loader production uses;
//! bd is never invoked for real — a recording runner that mimics `bd
//! create` in the ledger stands in for the CLI.

use std::cell::RefCell;
use std::io::Write as _;
use std::path::Path;

use tempfile::TempDir;

use crate::commands::pipeline::PipelineRun;
use crate::commands::pipeline::audit::{self, Random};
use crate::commands::pipeline::metrics::store::{
    self, AuditVerdict, EventKind, GateOutcomePayload, GateVerdict, Payload, PendingEvent,
};
use crate::commands::pipeline::orchestration::BdRunner;

/// Non-zero xorshift seed — zero collapses xorshift to all-zero draws.
const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// A fresh project root for one test's store fixtures.
fn root() -> TempDir {
    tempfile::tempdir().unwrap()
}

/// A ship-close run shipping one ticket.
fn run_fixture() -> PipelineRun {
    PipelineRun {
        run_id: "run-audit-1".to_string(),
        pipeline: "tdd-ro5".to_string(),
        topic: "wai-vqd8.11".to_string(),
        created_at: "2026-12-11T00:00:00Z".to_string(),
        current_step: 5,
        approvals: Default::default(),
        epic: None,
        child_issues: Vec::new(),
        child_runs: Vec::new(),
        handoff_artifact: None,
        bypasses: Vec::new(),
        degraded: None,
    }
}

/// Deterministic xorshift stand-in for the OS CSPRNG — seeded per test, so
/// the statistical bound is stable, never flaky.
struct XorShift(u64);

impl Random for XorShift {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

/// Collect every file path under `dir` as a `/`-relative name.
fn walk_files(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            walk_files(&path, &rel, out);
        } else {
            out.push(rel);
        }
    }
}

#[test]
fn audit_rate_zero_never_samples() {
    let mut rng = XorShift(SEED);
    assert!((0..1_000).all(|_| !audit::draw(0.0, &mut rng)));
}

#[test]
fn audit_rate_one_always_samples() {
    let mut rng = XorShift(SEED);
    assert!((0..1_000).all(|_| audit::draw(1.0, &mut rng)));
}

#[test]
fn audit_sample_rate_matches_level() {
    let rate = audit::level_rate("wai", "afk");
    assert!(
        (0.20 - rate).abs() < 1e-9,
        "L0 rate pinned at 20%, got {rate}"
    );
    let mut rng = XorShift(SEED);
    let trials = 20_000;
    let sampled = (0..trials).filter(|_| audit::draw(rate, &mut rng)).count();
    let frequency = sampled as f64 / trials as f64;
    assert!(
        (frequency - rate).abs() < 0.02,
        "sample frequency {frequency} drifted from rate {rate}"
    );
}

#[test]
fn recorded_draw_carries_ticket_level_timestamp_repo_lane() {
    let dir = root();
    let run = run_fixture();
    audit::record_ship_with(dir.path(), &run, 1.0, &mut XorShift(SEED)).unwrap();
    let events = store::load_events(dir.path()).unwrap();
    assert_eq!(events.len(), 2);
    let draw = match store::payload_of(&events[0]).unwrap() {
        Payload::AuditDraw(draw) => draw,
        other => panic!("expected audit_draw first, got {other:?}"),
    };
    assert_eq!(draw.ticket, "wai-vqd8.11");
    assert_eq!(draw.level, "L0");
    assert!(draw.sampled);
    let event = &events[0];
    let repo = dir.path().file_name().unwrap().to_str().unwrap();
    assert_eq!(event.repo.as_deref(), Some(repo));
    assert_eq!(event.lane.as_deref(), Some("afk"));
    assert_eq!(event.run_id.as_deref(), Some("run-audit-1"));
    assert_eq!(event.writer, "pipeline::audit");
    assert!(chrono::DateTime::parse_from_rfc3339(&event.ts).is_ok());
}

#[test]
fn per_ship_batch_totals_recorded() {
    let dir = root();
    let run = run_fixture();
    audit::record_ship_with(dir.path(), &run, 1.0, &mut XorShift(SEED)).unwrap();
    audit::record_ship_with(dir.path(), &run, 0.0, &mut XorShift(SEED)).unwrap();
    let events = store::load_events(dir.path()).unwrap();
    assert_eq!(events.len(), 4);
    let batches: Vec<_> = events
        .iter()
        .filter_map(|e| match store::payload_of(e).unwrap() {
            Payload::AuditBatch(batch) => Some(batch),
            _ => None,
        })
        .collect();
    assert_eq!(batches.len(), 2);
    assert_eq!((batches[0].total, batches[0].sampled), (1, 1));
    assert_eq!((batches[1].total, batches[1].sampled), (1, 0));
}

#[test]
fn draws_round_trip_through_real_chokepoint() {
    let dir = root();
    store::append(
        dir.path(),
        PendingEvent {
            writer: "tests::seed-chain".to_string(),
            run_id: None,
            repo: None,
            lane: None,
            payload: Payload::GateOutcome(GateOutcomePayload {
                step: "ship-close".to_string(),
                gate: "tests-pass".to_string(),
                outcome: GateVerdict::Pass,
                ticket: None,
                expiry: None,
            }),
        },
    )
    .unwrap();
    let run = run_fixture();
    audit::record_ship_with(dir.path(), &run, 1.0, &mut XorShift(SEED)).unwrap();
    audit::record_ship_with(dir.path(), &run, 0.0, &mut XorShift(SEED)).unwrap();
    let events = store::load_events(dir.path()).unwrap();
    assert_eq!(events.len(), 5);
    for (idx, event) in events.iter().enumerate() {
        assert_eq!(event.seq, idx as u64 + 1);
    }
    for pair in events.windows(2) {
        assert_eq!(pair[1].chain.prev_sha256, pair[0].chain.sha256);
    }
}

#[test]
fn sampling_writes_no_seed_file() {
    let dir = root();
    let run = run_fixture();
    let mut before = Vec::new();
    walk_files(dir.path(), "", &mut before);
    audit::record_ship_with(dir.path(), &run, 1.0, &mut XorShift(SEED)).unwrap();
    let mut after = Vec::new();
    walk_files(dir.path(), "", &mut after);
    for path in &after {
        assert!(
            !path.to_lowercase().contains("seed"),
            "seed-like file written: {path}"
        );
    }
    let mut expected = before;
    expected.push(".wai/metrics/events.jsonl".to_string());
    expected.push(".wai/metrics/events.lock".to_string());
    expected.sort();
    let mut written = after;
    written.sort();
    assert_eq!(written, expected);
}

// ─── verdicts (wai-vqd8.20) ──────────────────────────────────────────────────

/// bd runner that records every invocation and mimics `bd create` by
/// appending the created ticket to the project ledger, so the fingerprint
/// de-dup sees prior creates exactly like real bd; nothing spawns `bd`.
struct RecordingBd {
    calls: RefCell<Vec<Vec<String>>>,
}

impl BdRunner for RecordingBd {
    fn run(&self, project_root: &Path, args: &[String]) -> Result<String, String> {
        self.calls.borrow_mut().push(args.to_vec());
        if args.first().map(String::as_str) == Some("create") {
            record_create(project_root, args)?;
        }
        Ok(r#"{"id": "wai-esc1"}"#.to_string())
    }
}

/// The parsed `--metadata` value of a recorded bd call.
fn created_metadata(args: &[String]) -> serde_json::Value {
    let position = args
        .iter()
        .position(|arg| arg == "--metadata")
        .unwrap_or_else(|| panic!("no --metadata argument in {args:?}"));
    serde_json::from_str(&args[position + 1]).unwrap()
}

/// Append the created ticket to `.beads/issues.jsonl` like real bd does.
fn record_create(project_root: &Path, args: &[String]) -> Result<(), String> {
    let metadata = created_metadata(args);
    let beads = project_root.join(".beads");
    std::fs::create_dir_all(&beads).map_err(|e| e.to_string())?;
    let record = serde_json::json!({
        "_type": "issue",
        "id": "wai-esc1",
        "status": "open",
        "metadata": metadata,
    });
    let file = beads.join("issues.jsonl");
    let mut open = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .map_err(|e| e.to_string())?;
    writeln!(open, "{record}").map_err(|e| e.to_string())
}

/// Seed one sampled ship draw (rate 1.0) for the fixture run's ticket.
fn seed_sampled(dir: &TempDir) {
    let run = run_fixture();
    audit::record_ship_with(dir.path(), &run, 1.0, &mut XorShift(SEED)).unwrap();
}

/// Run a verdict through the recording runner: (runner, outcome).
fn try_verdict(
    dir: &TempDir,
    verdict: AuditVerdict,
    note: Option<&str>,
) -> (RecordingBd, Result<(), miette::Report>) {
    let bd = RecordingBd {
        calls: RefCell::new(Vec::new()),
    };
    let call = audit::VerdictCall {
        project_root: dir.path(),
        ticket: "wai-vqd8.11",
        verdict,
        note,
    };
    let outcome = audit::record_verdict_with(&call, &bd);
    (bd, outcome)
}

/// Every recorded `audit_sample` payload in store order.
fn sample_payloads(events: &[store::Event]) -> Vec<store::AuditSamplePayload> {
    events
        .iter()
        .filter_map(|event| match store::payload_of(event) {
            Ok(Payload::AuditSample(sample)) => Some(sample),
            _ => None,
        })
        .collect()
}

#[test]
fn verdict_on_unsampled_ticket_is_rejected_without_record() {
    let dir = root();
    let run = run_fixture();
    audit::record_ship_with(dir.path(), &run, 0.0, &mut XorShift(SEED)).unwrap();
    let (bd, outcome) = try_verdict(&dir, AuditVerdict::Good, None);
    let error = format!("{}", outcome.unwrap_err());
    assert!(
        error.contains("wai-vqd8.11"),
        "error names the ticket: {error}"
    );
    assert!(
        bd.calls.borrow().is_empty(),
        "no bug may be filed for an unsampled ticket"
    );
    let events = store::load_events(dir.path()).unwrap();
    assert_eq!(events.len(), 2, "only the draw + batch may exist");
    assert!(
        !events
            .iter()
            .any(|event| event.kind == EventKind::AuditSample)
    );
}

#[test]
fn good_verdict_records_event_only() {
    let dir = root();
    seed_sampled(&dir);
    let (bd, outcome) = try_verdict(&dir, AuditVerdict::Good, None);
    outcome.unwrap();
    assert!(bd.calls.borrow().is_empty(), "good must not file a bug");
    let events = store::load_events(dir.path()).unwrap();
    assert_eq!(events.len(), 3);
    let samples = sample_payloads(&events);
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].verdict, AuditVerdict::Good);
    assert_eq!(samples[0].ticket, "wai-vqd8.11");
    let sample = events
        .iter()
        .find(|e| e.kind == EventKind::AuditSample)
        .unwrap();
    assert_eq!(sample.writer, "pipeline::audit");
    assert!(chrono::DateTime::parse_from_rfc3339(&sample.ts).is_ok());
}

#[test]
fn escaped_verdict_files_bug_with_provenance() {
    let dir = root();
    seed_sampled(&dir);
    let (bd, outcome) = try_verdict(&dir, AuditVerdict::Escaped, Some("gate missed it"));
    outcome.unwrap();
    let calls = bd.calls.borrow();
    assert_eq!(calls.len(), 1, "exactly one create");
    let args = &calls[0];
    assert_eq!(args[0], "create");
    let title = &args[args.iter().position(|a| a == "--title").unwrap() + 1];
    assert!(
        title.contains("wai-vqd8.11"),
        "title names the ticket: {title}"
    );
    let body_idx = args.iter().position(|a| a == "--description").unwrap();
    assert!(
        args[body_idx + 1].contains("wai-vqd8.11"),
        "body names the audited ticket"
    );
    let metadata = created_metadata(args);
    assert_eq!(metadata["found_by"], "human");
    assert_eq!(metadata["escaped_from"], "wai-vqd8.11");
    let events = store::load_events(dir.path()).unwrap();
    let samples = sample_payloads(&events);
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].verdict, AuditVerdict::Escaped);
}

#[test]
fn duplicate_escaped_verdict_appends_note_not_new_bug() {
    let dir = root();
    seed_sampled(&dir);
    let (_, first) = try_verdict(&dir, AuditVerdict::Escaped, None);
    first.unwrap();
    let (bd, second) = try_verdict(&dir, AuditVerdict::Escaped, Some("still escaped"));
    second.unwrap();
    let calls = bd.calls.borrow();
    assert_eq!(calls.len(), 1, "no second create");
    assert_eq!(calls[0][0], "update");
    let note_idx = calls[0].iter().position(|a| a == "--append-notes").unwrap();
    let note = &calls[0][note_idx + 1];
    assert!(
        note.contains("wai-vqd8.11"),
        "note names the ticket: {note}"
    );
    let ledger = std::fs::read_to_string(dir.path().join(".beads/issues.jsonl")).unwrap();
    assert_eq!(ledger.lines().count(), 1, "exactly one filed bug");
    assert_eq!(
        sample_payloads(&store::load_events(dir.path()).unwrap()).len(),
        2
    );
}

#[test]
fn verdict_note_lands_in_record() {
    let dir = root();
    seed_sampled(&dir);
    let (_, outcome) = try_verdict(&dir, AuditVerdict::Good, Some("looked solid"));
    outcome.unwrap();
    let events = store::load_events(dir.path()).unwrap();
    let samples = sample_payloads(&events);
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].note.as_deref(), Some("looked solid"));
}
