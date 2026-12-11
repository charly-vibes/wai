//! Purpose: unit tests for the Arbiter metrics store (wai-vqd8.28 slices
//! wai-vqd8.8, wai-vqd8.15, wai-vqd8.17, EGRP G8).
//! Responsibilities: pin escape-rate computation from a beads-export fixture
//! with unknown and missing provenance counted in their own buckets (never
//! dropped), the human-found share, recall per reviewer_model with sample
//! sizes and explicit zero-sample models, the META rate per model and per
//! (repo × lane) including confirmed downgrades ingested from the
//! severity-audit sidecar ledgers, store round-trip with hash-chain
//! verification and tamper refusal, append validation, refresh idempotence,
//! and the stable JSON contract shape.
//! Rationale: autonomy levels ride on these numbers, so every assertion
//! observes recorded events through the same chokepoint production uses —
//! fixtures are written through the typed append API or the real refresh
//! path, never hand-edited into place.

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::commands::pipeline::metrics::store::{
    self, AppendError, CanaryKind, CanaryOutcomePayload, CanaryVerdict, EscapedFrom, FoundBy,
    GateOutcomePayload, GateVerdict, MetaFindingPayload, MetaSource, Payload, PendingEvent,
};
use crate::commands::pipeline::metrics::{DEFAULT_WINDOW, escapes, load_report, render_json};
use crate::commands::pipeline::severity_audit::{SeverityAuditLedger, SeverityMetaFlag};
use crate::commands::pipeline::typesafe::SeverityVerdict;

/// A fresh project root for one test's store and export fixtures.
fn root() -> TempDir {
    tempfile::tempdir().unwrap()
}

/// A closed beads-export task with a metadata lane.
fn task(id: &str, lane: Option<&str>) -> Value {
    json!({
        "_type": "issue",
        "id": id,
        "status": "closed",
        "issue_type": "task",
        "escaped_from": Value::Null,
        "found_by": Value::Null,
        "metadata": { "lane": lane },
    })
}

/// A closed beads-export bug with escape provenance fields.
fn bug(id: &str, escaped_from: Value, found_by: Value) -> Value {
    json!({
        "_type": "issue",
        "id": id,
        "status": "closed",
        "issue_type": "bug",
        "escaped_from": escaped_from,
        "found_by": found_by,
        "metadata": { "lane": Value::Null },
    })
}

fn write_export(dir: &TempDir, lines: &[Value]) {
    let beads = dir.path().join(".beads");
    std::fs::create_dir_all(&beads).unwrap();
    let body: String = lines
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(beads.join("issues.jsonl"), body + "\n").unwrap();
}

/// Envelope keys for one appended fixture event.
struct EventKey<'a> {
    repo: Option<&'a str>,
    lane: Option<&'a str>,
    run_id: Option<&'a str>,
}

fn at<'a>(repo: &'a str, lane: &'a str) -> EventKey<'a> {
    EventKey {
        repo: Some(repo),
        lane: Some(lane),
        run_id: None,
    }
}

fn at_run<'a>(repo: &'a str, lane: &'a str, run: &'a str) -> EventKey<'a> {
    EventKey {
        repo: Some(repo),
        lane: Some(lane),
        run_id: Some(run),
    }
}

fn append_event(dir: &TempDir, payload: Payload, key: EventKey<'_>) {
    store::append(
        dir.path(),
        PendingEvent {
            writer: "tests::metrics".to_string(),
            run_id: key.run_id.map(str::to_string),
            repo: key.repo.map(str::to_string),
            lane: key.lane.map(str::to_string),
            payload,
        },
    )
    .unwrap();
}

fn canary_injected(model: Option<&str>) -> Payload {
    Payload::CanaryInjected(store::CanaryInjectedPayload {
        canary_kind: CanaryKind::Review,
        defect_ref: "canary/off-by-one".to_string(),
        checkpoint: None,
        reviewer_model: model.map(str::to_string),
    })
}

fn canary_outcome(model: &str, verdict: CanaryVerdict) -> Payload {
    Payload::CanaryOutcome(CanaryOutcomePayload {
        canary_kind: CanaryKind::Review,
        defect_ref: "canary/off-by-one".to_string(),
        verdict,
        reviewer_model: model.to_string(),
        independence: None,
    })
}

fn downgrade(model: &str, finding: &str) -> Payload {
    Payload::MetaFinding(MetaFindingPayload {
        source: MetaSource::ConfirmedDowngrade,
        reviewer_model: model.to_string(),
        finding_ref: finding.to_string(),
    })
}

fn clean_outcome(ticket: &str) -> Payload {
    Payload::EscapeRecorded(store::EscapePayload {
        ticket: ticket.to_string(),
        escaped_from: EscapedFrom::None,
        found_by: None,
        frozen_scenario: None,
        export_sha256: Some("deadbeef".to_string()),
    })
}

fn key_report<'a>(
    report: &'a crate::commands::pipeline::metrics::MetricsReport,
    repo: &str,
    lane: &str,
) -> &'a crate::commands::pipeline::metrics::escapes::EscapeKeyReport {
    report
        .escapes
        .per_repo_lane
        .iter()
        .find(|k| k.repo == repo && k.lane == lane)
        .unwrap_or_else(|| panic!("no escape key {repo}/{lane}"))
}

fn model_recall<'a>(
    report: &'a crate::commands::pipeline::metrics::MetricsReport,
    model: &str,
) -> &'a crate::commands::pipeline::metrics::recall::RecallModelReport {
    report
        .recall
        .per_model
        .iter()
        .find(|m| m.reviewer_model == model)
        .unwrap_or_else(|| panic!("no recall entry for {model}"))
}

fn model_meta<'a>(
    report: &'a crate::commands::pipeline::metrics::MetricsReport,
    model: &str,
) -> &'a crate::commands::pipeline::metrics::meta::MetaModelReport {
    report
        .meta
        .per_model
        .iter()
        .find(|m| m.reviewer_model == model)
        .unwrap_or_else(|| panic!("no meta entry for {model}"))
}

/// A severity-audit sidecar ledger for `run_id` with one confirmed META.
fn write_ledger(dir: &TempDir, run_id: &str, finding_id: &str) {
    let ledger_dir = dir.path().join(".wai/pipeline-runs/severity-audit");
    std::fs::create_dir_all(&ledger_dir).unwrap();
    let ledger = SeverityAuditLedger {
        run_id: run_id.to_string(),
        degraded: None,
        metas: vec![SeverityMetaFlag {
            finding_id: finding_id.to_string(),
            confirmed: SeverityVerdict::Downgraded,
            at: "2026-12-11T00:00:00Z".to_string(),
        }],
        audited: vec![finding_id.to_string()],
    };
    std::fs::write(
        ledger_dir.join(format!("{run_id}.json")),
        serde_json::to_string(&ledger).unwrap(),
    )
    .unwrap();
}

/// Escape rate and human-found share from a beads-export fixture.
#[test]
fn escape_rate_computed_from_escaped_from_fixture() {
    let dir = root();
    write_export(
        &dir,
        &[
            task("wai-t1", Some("afk")),
            task("wai-t2", Some("design")),
            task("wai-t3", None),
            task("wai-t4", Some("afk")),
            bug("wai-b1", json!("wai-t1"), json!("human")),
            bug("wai-b2", json!("wai-t1"), json!("review")),
            bug("wai-b3", json!("ddl-gone"), json!("housekeeping")),
            bug("wai-b4", Value::Null, json!("human")),
            bug("wai-b5", json!("none"), json!("review")),
        ],
    );
    crate::commands::pipeline::metrics::refresh_in_project(dir.path()).unwrap();
    let report = load_report(dir.path(), None).unwrap();
    let afk = key_report(&report, "wai", "afk");
    assert_eq!(afk.observations, 4);
    assert_eq!(afk.escapes, 2);
    assert!((afk.escape_rate - 0.5).abs() < 1e-9);
    assert_eq!(afk.human_found, 1);
    assert!((afk.human_found_share.unwrap() - 0.5).abs() < 1e-9);
    assert_eq!(design_bucket(&report).observations, 1);
    assert_eq!(design_bucket(&report).escapes, 0);
    assert_eq!(key_report(&report, "wai", "unknown").observations, 1);
}

/// The design lane's own bucket, holding only its clean outcome.
fn design_bucket(
    report: &crate::commands::pipeline::metrics::MetricsReport,
) -> &crate::commands::pipeline::metrics::escapes::EscapeKeyReport {
    key_report(report, "wai", "design")
}

/// Unknown and missing provenance are counted buckets in the denominator.
#[test]
fn escape_unknown_and_missing_provenance_are_own_buckets() {
    let dir = root();
    write_export(
        &dir,
        &[
            bug("wai-b3", json!("ddl-gone"), json!("housekeeping")),
            bug("wai-b4", Value::Null, json!("human")),
        ],
    );
    crate::commands::pipeline::metrics::refresh_in_project(dir.path()).unwrap();
    let report = load_report(dir.path(), None).unwrap();
    let key = key_report(&report, "unknown", "unknown");
    assert_eq!(key.observations, 2);
    assert_eq!(key.escapes, 0);
    assert_eq!(key.unknown_provenance.escaped_from_unknown, 1);
    assert_eq!(key.unknown_provenance.missing_provenance, 1);
    assert_eq!(key.unknown_provenance.found_by_unknown, 1);
    assert!((key.unknown_provenance.escaped_from_unknown_share - 0.5).abs() < 1e-9);
    assert!((key.unknown_provenance.found_by_unknown_share - 0.5).abs() < 1e-9);
    assert!((key.escape_rate - 0.0).abs() < 1e-9);
}

/// The human-found share keeps unknown `found_by` values in the denominator.
#[test]
fn human_found_share_counts_unknown_found_by_in_denominator() {
    let dir = root();
    write_export(
        &dir,
        &[
            task("wai-t1", Some("afk")),
            bug("wai-b1", json!("wai-t1"), json!("human")),
            bug("wai-b2", json!("wai-t1"), json!("review")),
            bug("wai-b3", json!("ddl-gone"), json!("housekeeping")),
        ],
    );
    crate::commands::pipeline::metrics::refresh_in_project(dir.path()).unwrap();
    let report = load_report(dir.path(), None).unwrap();
    let afk = key_report(&report, "wai", "afk");
    assert_eq!(afk.escapes, 2);
    assert_eq!(afk.human_found, 1);
    assert!((afk.human_found_share.unwrap() - 0.5).abs() < 1e-9);
    let unknown = key_report(&report, "unknown", "unknown");
    assert_eq!(unknown.escapes, 0);
    assert_eq!(unknown.human_found, 0);
}

/// Values outside the enums and absent fields normalize and stay retained.
#[test]
fn export_normalizes_provenance_outside_the_enum() {
    let export = format!(
        "{}\n{}\n{}\n{}\n",
        bug("wai-x1", json!("ddl-gone"), json!("housekeeping")),
        bug("wai-x2", Value::Null, Value::Null),
        bug("wai-x3", json!("none"), Value::Null),
        task("wai-t1", Some("afk")),
    );
    let events = escapes::export_events(&export, "hash");
    assert_eq!(events.len(), 3);
    let payload_of = |id: &str| {
        events
            .iter()
            .find_map(|e| match &e.payload {
                Payload::EscapeRecorded(p) if p.ticket == id => Some((p.clone(), e.repo.clone())),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no event for {id}"))
    };
    let (x1, x1_repo) = payload_of("wai-x1");
    assert_eq!(x1.escaped_from, EscapedFrom::Unknown);
    assert_eq!(x1.found_by, Some(FoundBy::Unknown));
    assert_eq!(x1_repo.as_deref(), None);
    let (x2, _) = payload_of("wai-x2");
    assert_eq!(x2.escaped_from, EscapedFrom::Missing);
    assert_eq!(x2.found_by, Some(FoundBy::Unknown));
    let (t1_outcome, t1_repo) = payload_of("wai-t1");
    assert_eq!(t1_outcome.escaped_from, EscapedFrom::None);
    assert_eq!(t1_repo.as_deref(), Some("wai"));
}

/// Recall per reviewer_model over canary injections and outcomes.
#[test]
fn recall_computed_per_reviewer_model() {
    let dir = root();
    for _ in 0..3 {
        append_event(
            &dir,
            canary_injected(Some("model-a")),
            at_run("wai", "review", "r1"),
        );
    }
    append_event(
        &dir,
        canary_outcome("model-a", CanaryVerdict::Hit),
        at_run("wai", "review", "r1"),
    );
    append_event(
        &dir,
        canary_outcome("model-a", CanaryVerdict::Hit),
        at_run("wai", "review", "r1"),
    );
    append_event(
        &dir,
        canary_outcome("model-a", CanaryVerdict::Miss),
        at_run("wai", "review", "r1"),
    );
    for _ in 0..2 {
        append_event(
            &dir,
            canary_injected(Some("model-b")),
            at_run("wai", "review", "r2"),
        );
    }
    append_event(
        &dir,
        canary_outcome("model-b", CanaryVerdict::Hit),
        at_run("wai", "review", "r2"),
    );
    let report = load_report(dir.path(), None).unwrap();
    let a = model_recall(&report, "model-a");
    assert_eq!(a.injected, 3);
    assert_eq!(a.hits, 2);
    assert!((a.recall.unwrap() - 2.0 / 3.0).abs() < 1e-9);
    let b = model_recall(&report, "model-b");
    assert_eq!(b.injected, 2);
    assert_eq!(b.hits, 1);
    assert!((b.recall.unwrap() - 0.5).abs() < 1e-9);
}

/// A model with no canary samples is listed with sample size 0, recall null.
#[test]
fn zero_sample_model_reported_as_such() {
    let dir = root();
    append_event(
        &dir,
        downgrade("model-c", "F1"),
        at_run("wai", "review", "r3"),
    );
    let report = load_report(dir.path(), None).unwrap();
    let c = model_recall(&report, "model-c");
    assert_eq!(c.injected, 0);
    assert_eq!(c.hits, 0);
    assert!(c.recall.is_none());
    let parsed: Value = serde_json::from_str(&render_json(&report)).unwrap();
    let entry = parsed["recall"]["per_model"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["reviewer_model"] == "model-c")
        .unwrap();
    assert_eq!(entry["injected"], 0);
    assert!(entry["recall"].is_null());
}

/// META rate per model and per (repo × lane) with confirmed downgrades.
#[test]
fn meta_rate_reported_in_metrics_store() {
    let dir = root();
    append_event(
        &dir,
        canary_outcome("model-a", CanaryVerdict::Miss),
        at_run("wai", "review", "r1"),
    );
    append_event(
        &dir,
        canary_outcome("model-a", CanaryVerdict::Hit),
        at_run("wai", "review", "r2"),
    );
    write_ledger(&dir, "r3", "F1");
    let summary = crate::commands::pipeline::metrics::refresh_in_project(dir.path()).unwrap();
    assert_eq!(summary.metas_written, 1);
    let report = load_report(dir.path(), None).unwrap();
    let a = model_meta(&report, "model-a");
    assert_eq!(a.meta_findings, 1);
    assert_eq!(a.reviews, 2);
    assert!((a.meta_rate.unwrap() - 0.5).abs() < 1e-9);
    let default = model_meta(&report, "default");
    assert_eq!(default.meta_findings, 1);
    assert_eq!(default.reviews, 1);
    assert!((default.meta_rate.unwrap() - 1.0).abs() < 1e-9);
    let key = report
        .meta
        .per_repo_lane
        .iter()
        .find(|k| k.repo == "wai" && k.lane == "review")
        .unwrap();
    assert_eq!(key.meta_findings, 1);
    assert_eq!(key.reviews, 2);
    let unknown_key = report
        .meta
        .per_repo_lane
        .iter()
        .find(|k| k.repo == "unknown" && k.lane == "review")
        .unwrap();
    assert_eq!(unknown_key.meta_findings, 1);
    assert_eq!(unknown_key.reviews, 1);
}

/// Refresh against unchanged sources writes nothing new.
#[test]
fn refresh_is_idempotent_for_escapes_and_metas() {
    let dir = root();
    write_export(
        &dir,
        &[
            task("wai-t1", Some("afk")),
            bug("wai-b1", json!("wai-t1"), json!("human")),
        ],
    );
    write_ledger(&dir, "r1", "F1");
    let first = crate::commands::pipeline::metrics::refresh_in_project(dir.path()).unwrap();
    assert_eq!(first.escapes_written, 2);
    assert_eq!(first.metas_written, 1);
    let second = crate::commands::pipeline::metrics::refresh_in_project(dir.path()).unwrap();
    assert_eq!(second.escapes_written, 0);
    assert_eq!(second.escapes_skipped, 2);
    assert_eq!(second.metas_written, 0);
    assert_eq!(second.metas_skipped, 1);
    let report = load_report(dir.path(), None).unwrap();
    let afk = key_report(&report, "wai", "afk");
    assert_eq!(afk.observations, 2);
    assert_eq!(model_meta(&report, "default").meta_findings, 1);
}

/// Round-trip preserves typed payloads and the hash-chain linkage.
#[test]
fn store_round_trip_preserves_events_and_chain() {
    let dir = root();
    append_event(
        &dir,
        Payload::EscapeRecorded(store::EscapePayload {
            ticket: "wai-b1".to_string(),
            escaped_from: EscapedFrom::Ticket("wai-t1".to_string()),
            found_by: Some(FoundBy::Human),
            frozen_scenario: Some(true),
            export_sha256: Some("hash".to_string()),
        }),
        at("wai", "afk"),
    );
    append_event(
        &dir,
        Payload::GateOutcome(GateOutcomePayload {
            step: "green".to_string(),
            gate: "tests-pass".to_string(),
            outcome: GateVerdict::Skip,
            ticket: Some("wai-1".to_string()),
            expiry: Some("2027-01-01".to_string()),
        }),
        at("wai", "test"),
    );
    append_event(&dir, canary_injected(None), at("wai", "review"));
    let events = store::load_events(dir.path()).unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].seq, 1);
    assert_eq!(events[2].seq, 3);
    assert_eq!(events[0].repo.as_deref(), Some("wai"));
    assert_eq!(events[0].writer, "tests::metrics");
    let Payload::EscapeRecorded(escape) = store::payload_of(&events[0]).unwrap() else {
        panic!("expected escape payload");
    };
    assert_eq!(
        escape.escaped_from,
        EscapedFrom::Ticket("wai-t1".to_string())
    );
    assert_eq!(escape.found_by, Some(FoundBy::Human));
    assert_eq!(escape.frozen_scenario, Some(true));
    assert_eq!(events[1].chain.prev_sha256, events[0].chain.sha256);
    assert_eq!(events[2].chain.prev_sha256, events[1].chain.sha256);
    assert!(!events[0].chain.sha256.is_empty());
}

/// A hand-edited store is refused with the first bad line named.
#[test]
fn tampered_store_reported_and_aggregates_refused() {
    let dir = root();
    append_event(&dir, clean_outcome("wai-t1"), at("wai", "afk"));
    append_event(&dir, clean_outcome("wai-t2"), at("wai", "afk"));
    let path = store::store_path(dir.path());
    let content = std::fs::read_to_string(&path).unwrap();
    let tampered = content.replace("wai-t2", "wai-T2");
    std::fs::write(&path, tampered).unwrap();
    let err = format!("{}", store::load_events(dir.path()).unwrap_err());
    assert!(err.contains("line 2"), "got: {err}");
    assert!(load_report(dir.path(), None).is_err());
}

/// A skip outcome without ticket + expiry is rejected, nothing written (G2).
#[test]
fn append_rejects_skip_outcome_without_ticket_and_expiry() {
    let dir = root();
    let skip = Payload::GateOutcome(GateOutcomePayload {
        step: "green".to_string(),
        gate: "tests-pass".to_string(),
        outcome: GateVerdict::Skip,
        ticket: None,
        expiry: None,
    });
    assert!(matches!(
        store::append(
            dir.path(),
            PendingEvent {
                writer: "tests".to_string(),
                run_id: None,
                repo: None,
                lane: None,
                payload: skip,
            },
        ),
        Err(AppendError::Invalid(_))
    ));
    assert!(store::load_events(dir.path()).unwrap().is_empty());
    let skip_ok = Payload::GateOutcome(GateOutcomePayload {
        step: "green".to_string(),
        gate: "tests-pass".to_string(),
        outcome: GateVerdict::Skip,
        ticket: Some("wai-1".to_string()),
        expiry: Some("2027-01-01".to_string()),
    });
    store::append(
        dir.path(),
        PendingEvent {
            writer: "tests".to_string(),
            run_id: None,
            repo: None,
            lane: None,
            payload: skip_ok,
        },
    )
    .unwrap();
    assert_eq!(store::load_events(dir.path()).unwrap().len(), 1);
}

/// Seq gaps, garbage lines, and incomplete envelopes abort the load.
#[test]
fn load_rejects_structurally_broken_stores() {
    let good = |dir: &TempDir| {
        append_event(dir, clean_outcome("wai-t1"), at("wai", "afk"));
        std::fs::read_to_string(store::store_path(dir.path())).unwrap()
    };
    let dir = root();
    let body = good(&dir);
    std::fs::write(
        store::store_path(dir.path()),
        body.replace("\"seq\":1", "\"seq\":7"),
    )
    .unwrap();
    assert!(store::load_events(dir.path()).is_err());
    let dir = root();
    std::fs::write(
        store::store_path(dir.path()),
        format!("{}not-json\n", good(&dir)),
    )
    .unwrap();
    assert!(store::load_events(dir.path()).is_err());
    let dir = root();
    let line = good(&dir);
    let mut stripped: Value = serde_json::from_str(line.trim()).unwrap();
    stripped["writer"] = Value::Null;
    std::fs::write(store::store_path(dir.path()), format!("{stripped}\n")).unwrap();
    assert!(store::load_events(dir.path()).is_err());
}

/// The JSON contract carries every figure with its sample size.
#[test]
fn json_surface_shape_is_stable() {
    let report = json_shape_report();
    let parsed: Value = serde_json::from_str(&render_json(&report)).unwrap();
    assert_eq!(parsed["window"], DEFAULT_WINDOW);
    let key = &parsed["escapes"]["per_repo_lane"][0];
    assert_fields(
        key,
        "escapes key",
        &[
            "repo",
            "lane",
            "observations",
            "escapes",
            "escape_rate",
            "human_found",
            "human_found_share",
            "unknown_provenance",
        ],
    );
    assert_fields(
        &key["unknown_provenance"],
        "bucket",
        &[
            "escaped_from_unknown",
            "missing_provenance",
            "found_by_unknown",
            "escaped_from_unknown_share",
            "found_by_unknown_share",
        ],
    );
    assert_fields(
        &parsed["recall"]["per_model"][0],
        "recall entry",
        &["reviewer_model", "injected", "hits", "recall"],
    );
    assert_fields(
        &parsed["meta"]["per_model"][0],
        "meta entry",
        &["reviewer_model", "meta_findings", "reviews", "meta_rate"],
    );
    assert_fields(
        &parsed["meta"]["per_repo_lane"][0],
        "meta key",
        &["repo", "lane", "meta_findings", "reviews", "meta_rate"],
    );
}

/// A refreshed export-and-canary store, folded into its report.
fn json_shape_report() -> crate::commands::pipeline::metrics::MetricsReport {
    let dir = root();
    write_export(
        &dir,
        &[
            task("wai-t1", Some("afk")),
            bug("wai-b1", json!("wai-t1"), json!("human")),
        ],
    );
    crate::commands::pipeline::metrics::refresh_in_project(dir.path()).unwrap();
    append_event(
        &dir,
        canary_injected(Some("model-a")),
        at_run("wai", "review", "r1"),
    );
    append_event(
        &dir,
        canary_outcome("model-a", CanaryVerdict::Miss),
        at_run("wai", "review", "r1"),
    );
    load_report(dir.path(), None).unwrap()
}

/// Every listed field must be present on the parsed object.
fn assert_fields(object: &Value, label: &str, fields: &[&str]) {
    for field in fields {
        assert!(object.get(field).is_some(), "{label} lacks {field}");
    }
}

/// Absent and eventless stores both yield zeroed aggregates, exit 0.
#[test]
fn empty_store_yields_zeroed_aggregates() {
    let dir = root();
    let report = load_report(dir.path(), None).unwrap();
    assert_eq!(report.window, DEFAULT_WINDOW);
    assert!(report.escapes.per_repo_lane.is_empty());
    assert!(report.recall.per_model.is_empty());
    assert!(report.meta.per_model.is_empty());
    assert!(report.meta.per_repo_lane.is_empty());
    std::fs::create_dir_all(store::store_path(dir.path()).parent().unwrap()).unwrap();
    std::fs::write(store::store_path(dir.path()), "").unwrap();
    let report = load_report(dir.path(), None).unwrap();
    assert!(report.escapes.per_repo_lane.is_empty());
    assert_eq!(report.recall.per_model.len(), 0);
}

/// The escape rate folds over only the last N observations per key.
#[test]
fn window_limits_escape_observations() {
    let dir = root();
    for i in 0..6 {
        append_event(&dir, clean_outcome(&format!("wai-t{i}")), at("wai", "afk"));
    }
    let full = load_report(dir.path(), Some(5)).unwrap();
    let key = key_report(&full, "wai", "afk");
    assert_eq!(full.window, 5);
    assert_eq!(key.observations, 5);
    assert_eq!(key.escapes, 0);
    let default = load_report(dir.path(), None).unwrap();
    assert_eq!(default.window, 50);
    assert_eq!(key_report(&default, "wai", "afk").observations, 6);
}
