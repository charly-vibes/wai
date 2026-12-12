//! Purpose: unit tests for the ship-time audit sampler (wai-vqd8.11, EGRP
//! Q1/Q7).
//! Responsibilities: pin the level-rate table bounds (rate 0 never samples,
//! rate 1 always samples, L0 pinned at 20%), the statistical match of the
//! drawn sample frequency to the level rate over many draws, the recorded
//! `audit_draw` event's fields (ticket, level, timestamp, repo × lane,
//! writer, run id), the per-ship `audit_batch` totals for sampled and
//! unsampled ships, the round-trip through the real validating append
//! chokepoint with hash-chain verification, and the absence of any seed-like
//! file after sampling.
//! Rationale: unpredictability is the sampler's contract (no deterministic
//! schedule, no readable seed), so bounds and a seeded test-local xorshift
//! stand in for the OS CSPRNG while every recorded observation is observed
//! through the same append chokepoint and verified loader production uses.

use std::path::Path;

use tempfile::TempDir;

use crate::commands::pipeline::PipelineRun;
use crate::commands::pipeline::audit::{self, Random};
use crate::commands::pipeline::metrics::store::{
    self, GateOutcomePayload, GateVerdict, Payload, PendingEvent,
};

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
