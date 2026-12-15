//! Purpose: unit tests for the Arbiter severity audit (wai-vqd8.22, EGRP
//! G3/Q11 interim).
//! Responsibilities: pin the ordering-independent 20% draw (ranked by a hash
//! of finding id + run id, never by reviewer output position), the
//! always-included HIGH+ findings, META recording on confirmed downgrades
//! with the reviewer's original rating left untouched, the DEGRADED ledger
//! (no silent pass) when TypeSafe cannot answer, the flag-gated dispatch at
//! the verify step, and the tdd-ro5 template wiring (10 steps, verify step
//! enables the audit, installed copy identical to the built-in).
//! Rationale: the reviewer must not grade its own severities, so every
//! assertion here observes what wai itself drew, asked, and recorded — the
//! verdicts come from stubbed asks or the mechanical Stage A pre-gate, and
//! no test touches the network.

use std::cell::RefCell;
use std::rc::Rc;

use crate::commands::pipeline::findings::{
    Finding, FindingKind, FindingStatus, Location, Severity,
};
use crate::commands::pipeline::model::VerifyGate;
use crate::commands::pipeline::severity_audit::{
    AskFinding, SeverityAuditLedger, SeverityVerdict, audit_sample, audit_with, read_ledger,
};
use crate::commands::pipeline::{PipelineRun, PipelineStep, load_pipeline_toml};

use super::tests_gates::{
    review_failures, review_run, run_step_tags, verify_step, write_review_body,
};

/// One open finding with cited location and quotable evidence, so Stage A
/// passes it to the ask.
fn finding(id: &str, severity: Severity) -> Finding {
    Finding {
        id: id.to_string(),
        severity,
        location: Location {
            path: "src/lib.rs".to_string(),
            line: 10,
        },
        kind: FindingKind::Presence,
        evidence_level: crate::commands::pipeline::findings::EvidenceLevel::E0,
        evidence: "quoted evidence line".to_string(),
        status: FindingStatus::Open,
        resolution: None,
    }
}

/// Blank the evidence: Stage A fabricates mechanically, without any request.
fn without_evidence(mut f: Finding) -> Finding {
    f.evidence.clear();
    f
}

/// A review set: one critical, one high, five medium, two low.
fn mixed_findings() -> Vec<Finding> {
    let mut findings = vec![
        finding("FC", Severity::Critical),
        finding("FH", Severity::High),
    ];
    for i in 0..5 {
        findings.push(finding(&format!("FM{i}"), Severity::Medium));
    }
    for i in 0..2 {
        findings.push(finding(&format!("FL{i}"), Severity::Low));
    }
    findings
}

/// Ten medium findings: a draw pool big enough to pin the 20% ratio.
fn medium_pool() -> Vec<Finding> {
    (0..10)
        .map(|i| finding(&format!("F{i:02}"), Severity::Medium))
        .collect()
}

/// The drawn subset as finding ids, in sample order.
fn drawn_ids(findings: &[Finding], run_id: &str) -> Vec<String> {
    audit_sample(findings, run_id)
        .into_iter()
        .map(|i| findings[i].id.clone())
        .collect()
}

/// The review's findings block, written by the real serializer's schema.
fn findings_block(findings: &[Finding]) -> String {
    let block = serde_json::json!({ "findings": findings });
    format!("```egrp-findings\n{block}\n```")
}

/// A review artifact of the run, tagged onto the verify step.
fn write_verify_review(dir: &tempfile::TempDir, findings: &[Finding]) {
    let frontmatter = format!(
        "{}\nseverity: {{critical: 1, high: 1}}",
        run_step_tags("verify")
    );
    write_review_body(
        dir,
        "review-audit.md",
        &frontmatter,
        &findings_block(findings),
    );
}

/// The verify step with only the severity audit enabled.
fn audit_step() -> PipelineStep {
    verify_step(
        "verify",
        VerifyGate {
            severity_audit: true,
            ..Default::default()
        },
    )
}

/// The written review artifact's body, for rating-preservation assertions.
fn review_body(dir: &tempfile::TempDir) -> String {
    let path = crate::config::projects_dir(dir.path())
        .join("proj")
        .join("reviews")
        .join("review-audit.md");
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn severity_sample_drawn_by_arbiter_not_reviewer() {
    let findings = medium_pool();
    let drawn = drawn_ids(&findings, "run-7");

    let mut shuffled = findings.clone();
    shuffled.reverse();
    let mut redrawn = drawn_ids(&shuffled, "run-7");
    redrawn.sort();

    let mut stable = drawn.clone();
    stable.sort();
    assert_eq!(
        stable, redrawn,
        "the draw must key on finding id + run id, not on reviewer ordering"
    );
    assert_eq!(drawn.len(), 2, "ceil(20% of 10) findings are drawn");
    assert_eq!(
        drawn,
        drawn_ids(&findings, "run-7"),
        "the draw is stable for a run"
    );
}

#[test]
fn all_high_plus_findings_always_audited() {
    let findings = mixed_findings();
    for run_id in ["r1", "r2", "r3", "r4", "r5"] {
        let drawn = drawn_ids(&findings, run_id);
        assert!(
            drawn.contains(&"FC".to_string()),
            "critical always audited ({run_id})"
        );
        assert!(
            drawn.contains(&"FH".to_string()),
            "high always audited ({run_id})"
        );
    }
}

#[test]
fn confirmed_downgrade_records_meta_and_keeps_original_rating() {
    let dir = tempfile::tempdir().unwrap();
    let findings = vec![
        finding("FM1", Severity::Medium),
        finding("FH", Severity::High),
    ];
    write_verify_review(&dir, &findings);

    let asked: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let tracked = Rc::clone(&asked);
    let ask: AskFinding = &move |f: &Finding| {
        tracked.borrow_mut().push(f.id.clone());
        if f.id == "FM1" {
            Ok(SeverityVerdict::Downgraded)
        } else {
            Ok(SeverityVerdict::Confirmed)
        }
    };
    let run = review_run();
    let sampled = audit_sample(&findings, &run.run_id);
    let failures = audit_with(&run, &audit_step(), dir.path(), ask);
    assert!(failures.is_empty(), "the audit is observational");

    let ledger: SeverityAuditLedger = read_ledger(dir.path(), &run.run_id).unwrap();
    assert_eq!(
        sampled.len(),
        2,
        "ceil(20%) draws the sole non-HIGH finding beside the always-audited HIGH"
    );
    assert_eq!(
        asked.borrow().len(),
        sampled.len(),
        "every sampled finding is asked"
    );
    assert_eq!(ledger.audited.len(), sampled.len());
    assert_eq!(ledger.metas.len(), 1, "one META flag for the downgrade");
    assert_eq!(ledger.metas[0].finding_id, "FM1");
    assert_eq!(ledger.metas[0].confirmed, SeverityVerdict::Downgraded);
    assert!(ledger.degraded.is_none());

    let body = review_body(&dir);
    assert!(
        body.contains("\"severity\":\"medium\""),
        "the reviewer's original rating stays on the finding, flagged only"
    );
}

#[test]
fn typesafe_unavailable_marks_degraded_without_passing() {
    let dir = tempfile::tempdir().unwrap();
    let findings = vec![
        finding("FM1", Severity::Medium),
        finding("FH", Severity::High),
    ];
    write_verify_review(&dir, &findings);

    let ask: AskFinding = &|_: &Finding| Err("TYPESAFE_API_KEY is not set".to_string());
    let run = review_run();
    audit_with(&run, &audit_step(), dir.path(), ask);

    let ledger = read_ledger(dir.path(), &run.run_id).unwrap();
    let degraded = ledger
        .degraded
        .expect("TypeSafe unavailability degrades the audit");
    assert!(degraded.reason.contains("TYPESAFE_API_KEY"));
    assert!(
        ledger.audited.is_empty(),
        "unaudited findings are never recorded as audited"
    );
    assert!(ledger.metas.is_empty());
}

#[test]
fn verify_gate_dispatches_audit_only_when_enabled() {
    let dir = tempfile::tempdir().unwrap();
    let findings = vec![without_evidence(finding("FM", Severity::Medium))];
    write_verify_review(&dir, &findings);

    let run: PipelineRun = review_run();
    let failures = review_failures(&audit_step(), &run, &dir);
    assert!(failures.is_empty());

    let ledger = read_ledger(dir.path(), &run.run_id).unwrap();
    assert_eq!(ledger.audited, ["FM"]);
    assert_eq!(ledger.metas.len(), 1);
    assert_eq!(ledger.metas[0].confirmed, SeverityVerdict::Fabricated);
}

#[test]
fn severity_audit_disabled_runs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let findings = vec![without_evidence(finding("FM", Severity::Medium))];
    write_verify_review(&dir, &findings);

    let run = review_run();
    let step = verify_step("verify", VerifyGate::default());
    review_failures(&step, &run, &dir);

    assert!(
        read_ledger(dir.path(), &run.run_id).is_none(),
        "flag off: no audit runs, no ledger exists"
    );
}

#[test]
fn tdd_ro5_template_enables_severity_audit_on_verify() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/templates/tdd-ro5.toml");
    let def = load_pipeline_toml(&path).unwrap();
    assert_eq!(def.steps.len(), 10);

    let verify = def.steps.iter().find(|s| s.id == "verify").unwrap();
    let vg = verify.gate.as_ref().unwrap().verify.as_ref().unwrap();
    assert!(
        vg.severity_audit,
        "the verify step enables the severity audit"
    );
    assert!(
        verify.prompt.contains("audits severities"),
        "the prompt tells the reviewer the Arbiter audits severities"
    );
    assert!(verify.prompt.contains("no self-assessment needed"));
}

#[test]
fn installed_tdd_ro5_template_matches_builtin() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let builtin = std::fs::read(root.join("src/templates/tdd-ro5.toml")).unwrap();
    let installed = std::fs::read(root.join(".ddl/wai/resources/pipelines/tdd-ro5.toml")).unwrap();
    assert_eq!(
        builtin, installed,
        "the installed pipeline must mirror the built-in template"
    );
}
