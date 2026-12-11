//! Purpose: unit tests for structured review findings and the E1 evidence
//! check (wai-vqd8.3).
//! Responsibilities: parse/serialize round-trips including every field,
//! count-only backward compatibility, malformed-block errors,
//! whitespace-normalised E1 verification at the cited location, gate-view
//! blocking vs demotion semantics, and the fix-review-exit integration.
//! Rationale: the resolved-review gate may only block machine-checked E1
//! evidence on open high+ findings; these tests pin that exact boundary.

use crate::commands::pipeline::findings::{
    EvidenceLevel, Finding, FindingKind, FindingStatus, Location, Severity,
    evaluate_findings_with_agreement, parse_findings, serialize_findings, verify_e1,
};
use crate::commands::pipeline::model::ProceduralGate;

use super::tests_gates::{
    review_failures, review_run, review_step, run_step_tags, write_review_body,
};

/// Helper: a finding with the given identity; evidence defaults to the body
/// of the lib.rs fixture written by `write_lib_fixture`.
fn finding(id: &str, severity: Severity, status: FindingStatus, level: EvidenceLevel) -> Finding {
    Finding {
        id: id.to_string(),
        severity,
        location: Location {
            path: "src/lib.rs".to_string(),
            line: 2,
        },
        kind: FindingKind::Presence,
        evidence_level: level,
        evidence: "let value = compute();".to_string(),
        status,
        resolution: None,
    }
}

/// Helper: tempdir with a project-root `src/lib.rs` whose line 2 is
/// `let value = compute();`.
fn lib_fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(
        dir.path().join("src/lib.rs"),
        "fn main() {\nlet value = compute();\n}\n",
    )
    .unwrap();
    dir
}

/// Helper: the findings fence wrapping `json`.
fn block(json: &str) -> String {
    format!("```egrp-findings\n{json}\n```")
}

#[test]
fn parse_serialize_roundtrip_all_fields() {
    let body = block(
        r#"{"findings":[
            {"id":"F1","severity":"critical","location":{"path":"src/lib.rs","line":42},
             "kind":"false-statement","evidence_level":"E1","evidence":"return 42;",
             "status":"open"},
            {"id":"F2","severity":"low","location":{"path":"a/b.rs","line":7},
             "kind":"absence","evidence_level":"E0","evidence":"no test",
             "status":"resolved","resolution":"added in 3f2a"},
            {"id":"F3","severity":"medium","location":{"path":"c.rs","line":1},
             "kind":"presence","evidence_level":"E2","evidence":"diff shows",
             "status":"deferred","resolution":"next quarter"}]}"#,
    );
    let parsed = parse_findings(&body).unwrap();
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].id, "F1");
    assert_eq!(parsed[0].severity, Severity::Critical);
    assert_eq!(
        parsed[0].location,
        Location {
            path: "src/lib.rs".to_string(),
            line: 42
        }
    );
    assert_eq!(parsed[0].kind, FindingKind::FalseStatement);
    assert_eq!(parsed[0].evidence_level, EvidenceLevel::E1);
    assert_eq!(parsed[0].status, FindingStatus::Open);
    assert_eq!(parsed[1].kind, FindingKind::Absence);
    assert_eq!(parsed[1].resolution.as_deref(), Some("added in 3f2a"));
    assert_eq!(parsed[2].status, FindingStatus::Deferred);
    let again = parse_findings(&serialize_findings(&parsed)).unwrap();
    assert_eq!(again, parsed);
}

#[test]
fn count_only_review_parses_empty() {
    let content = "---\ntags: [pipeline-run:r]\n---\n\nprose only, no findings block\n";
    assert!(parse_findings(content).unwrap().is_empty());
}

#[test]
fn malformed_findings_block_is_an_error() {
    let body = "```egrp-findings\nnot json at all\n```";
    assert!(parse_findings(body).is_err());
    let body = "```egrp-findings\n{\"findings\":[]}";
    assert!(parse_findings(body).is_err());
}

#[test]
fn e1_quote_present_with_whitespace_drift_is_checked() {
    let dir = lib_fixture();
    // Drift: extra indentation and a line break inside the quote.
    let mut f = finding("F1", Severity::High, FindingStatus::Open, EvidenceLevel::E1);
    f.evidence = "let    value\n= compute();".to_string();
    let outcome = verify_e1(&f, dir.path());
    assert!(outcome.checked, "detail: {}", outcome.detail);
}

#[test]
fn e1_quote_at_wrong_location_is_rejected() {
    let dir = lib_fixture();
    let mut f = finding("F1", Severity::High, FindingStatus::Open, EvidenceLevel::E1);
    f.location.line = 300;
    let outcome = verify_e1(&f, dir.path());
    assert!(!outcome.checked, "detail: {}", outcome.detail);
}

#[test]
fn absent_e1_quote_demotes_to_e0_not_blocking() {
    let dir = lib_fixture();
    let mut f = finding("F1", Severity::High, FindingStatus::Open, EvidenceLevel::E1);
    f.evidence = "this quote appears nowhere".to_string();
    let eval = evaluate_findings_with_agreement(&[f], "rev.md", dir.path(), &[]);
    assert!(eval.blocking.is_empty(), "got: {:?}", eval.blocking);
    assert!(
        eval.notes
            .iter()
            .any(|n| n.contains("F1") && n.contains("demoted to E0")),
        "got: {:?}",
        eval.notes
    );
}

#[test]
fn resolved_and_e0_findings_never_block() {
    let dir = lib_fixture();
    let eval = evaluate_findings_with_agreement(
        &[
            finding(
                "F1",
                Severity::Critical,
                FindingStatus::Resolved,
                EvidenceLevel::E1,
            ),
            finding("F2", Severity::High, FindingStatus::Open, EvidenceLevel::E0),
        ],
        "rev.md",
        dir.path(),
        &[],
    );
    assert!(eval.blocking.is_empty(), "got: {:?}", eval.blocking);
}

#[test]
fn fix_review_blocks_on_unresolved_high_with_checked_e1() {
    let dir = lib_fixture();
    let step = review_step(
        "fix-review",
        ProceduralGate {
            require_resolved_review: true,
            max_critical: Some(0),
            ..Default::default()
        },
    );
    let body = block(
        r#"{"findings":[{"id":"F9","severity":"high","location":{"path":"src/lib.rs","line":2},
            "kind":"presence","evidence_level":"E1","evidence":"let value = compute();",
            "status":"open"}]}"#,
    );
    write_review_body(
        &dir,
        "refix.md",
        &format!(
            "{}\nseverity: {{critical: 0, high: 1}}",
            run_step_tags("fix-review")
        ),
        &body,
    );
    let failures = review_failures(&step, &review_run(), &dir);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("F9") && f.contains("high")),
        "got: {failures:?}"
    );
}

#[test]
fn fix_review_passes_when_high_finding_resolved_or_e0() {
    let dir = lib_fixture();
    let step = review_step(
        "fix-review",
        ProceduralGate {
            require_resolved_review: true,
            max_critical: Some(0),
            ..Default::default()
        },
    );
    let body = block(
        r#"{"findings":[
            {"id":"F9","severity":"high","location":{"path":"src/lib.rs","line":2},
             "kind":"presence","evidence_level":"E1","evidence":"let value = compute();",
             "status":"resolved","resolution":"fixed"},
            {"id":"F7","severity":"critical","location":{"path":"src/lib.rs","line":1},
             "kind":"absence","evidence_level":"E0","evidence":"no guard",
             "status":"open"}]}"#,
    );
    write_review_body(
        &dir,
        "refix.md",
        &format!(
            "{}\nseverity: {{critical: 0, high: 1}}",
            run_step_tags("fix-review")
        ),
        &body,
    );
    let failures = review_failures(&step, &review_run(), &dir);
    assert!(failures.is_empty(), "got: {failures:?}");
}
