//! Purpose: unit tests for the TypeSafe severity client and the DEGRADED
//! run flag (wai-vqd8.30).
//! Responsibilities: prove Stage A fabricates without an API call, key
//! absence / HTTP failure degrade the run with a persisted reason, 2xx
//! verdicts parse per the contract's response semantics, old run files
//! without the `degraded` field still load, and `wai pipeline current`
//! surfaces the flag. All HTTP goes through the injected closure — no test
//! touches the network.
//! Rationale: red-gate ticket evidence for wai-vqd8.30; degradation paths
//! must never be silent (EGRP G9).

use std::cell::Cell;
use std::rc::Rc;

use super::orchestration::pipeline_current_status;
use super::typesafe::{
    API_KEY_ENV, HttpOutcome, SeverityQuestion, SeverityVerdict, ask_severity, mark_degraded,
    severity_question,
};
use crate::commands::pipeline::model::PipelineRun;
use std::fs;

/// Boxed stub hop (keeps clippy type_complexity out of the fn signature).
type HttpStub = Box<dyn Fn(&str, &str, &str) -> HttpOutcome>;

/// One question past Stage A (non-blank declaration and evidence).
fn question() -> SeverityQuestion<'static> {
    SeverityQuestion {
        id: "F-1",
        declaration: "src/lib.rs:10 omits the retry guard",
        claimed_severity: "high",
        evidence: "no retry guard exists at the cited location",
    }
}

/// A plain non-degraded run.
fn run() -> PipelineRun {
    PipelineRun {
        run_id: "test-run".to_string(),
        pipeline: "tdd".to_string(),
        topic: "topic".to_string(),
        created_at: "2026-12-11T00:00:00Z".to_string(),
        current_step: 0,
        approvals: std::collections::HashMap::new(),
        epic: None,
        child_issues: Vec::new(),
        child_runs: Vec::new(),
        handoff_artifact: None,
        bypasses: Vec::new(),
        degraded: None,
    }
}

/// Counting stub hop: answers `status`/`body`, owns the counter.
fn stub(calls: Rc<Cell<u32>>, status: u16, body: String) -> HttpStub {
    Box::new(move |_url: &str, _key: &str, _b: &str| {
        calls.set(calls.get() + 1);
        Ok((status, body.clone()))
    })
}

#[test]
fn missing_typesafe_key_marks_run_degraded() {
    let previous = std::env::var(API_KEY_ENV).ok();
    unsafe { std::env::remove_var(API_KEY_ENV) };
    let outcome = severity_question("F-1", "claim at src/lib.rs:10", "high", "a real quote");
    match previous {
        Some(value) => unsafe { std::env::set_var(API_KEY_ENV, value) },
        None => unsafe { std::env::remove_var(API_KEY_ENV) },
    }

    let reason = outcome.expect_err("absent key must degrade").to_string();
    assert!(
        reason.contains(API_KEY_ENV),
        "reason should name the env var, got: {reason}"
    );

    let mut run = run();
    mark_degraded(&mut run, &reason);
    let flag = run
        .degraded
        .as_ref()
        .expect("run must carry the degraded flag");
    assert!(flag.reason.contains(API_KEY_ENV));
    assert!(!flag.at.is_empty(), "degraded flag must record when");

    let yml = serde_yml::to_string(&run).expect("serialise run");
    let back: PipelineRun = serde_yml::from_str(&yml).expect("reload run");
    assert_eq!(back.degraded.as_ref().unwrap().reason, flag.reason);
    assert_eq!(back.degraded.as_ref().unwrap().at, flag.at);
}

#[test]
fn api_http_error_marks_run_degraded() {
    let calls = Rc::new(Cell::new(0u32));
    let post = stub(calls.clone(), 500, r#"{"error":"boom"}"#.to_string());
    let outcome = ask_severity(&question(), Some("k"), &post);

    assert_eq!(calls.get(), 1, "the request must actually be attempted");
    let reason = outcome.expect_err("HTTP 500 must degrade").to_string();
    assert!(
        reason.contains("500"),
        "reason should carry the status, got: {reason}"
    );

    let mut run = run();
    mark_degraded(&mut run, &reason);
    assert!(run.degraded.as_ref().unwrap().reason.contains("500"));
}

#[test]
fn downgraded_verdict_parsed_from_2xx() {
    let answer = |choice: &'static str| {
        format!(
            r#"{{"model":"jev-latest","answers":{{"severity_F-1":{{"type":"choice","choice":"{choice}","confidence":0.9}}}},"usage":{{"input_tokens":10,"output_tokens":2}}}}"#
        )
    };
    let cases: Vec<(&'static str, SeverityVerdict)> = vec![
        ("downgrade", SeverityVerdict::Downgraded),
        ("confirmed", SeverityVerdict::Confirmed),
        ("unconfirmable", SeverityVerdict::Confirmed),
    ];
    for (choice, expected) in cases {
        let calls = Rc::new(Cell::new(0u32));
        let post = stub(calls.clone(), 200, answer(choice));
        let verdict = ask_severity(&question(), Some("k"), &post).expect("2xx parses");
        assert_eq!(verdict, expected, "choice '{choice}' maps wrong");
        assert_eq!(calls.get(), 1);
    }
}

#[test]
fn fabricated_without_api_call() {
    let calls = Rc::new(Cell::new(0u32));
    let post = stub(calls.clone(), 200, r#"{"answers":{}}"#.to_string());

    let verdict = ask_severity(
        &SeverityQuestion {
            id: "F-2",
            declaration: "src/lib.rs:10 omits the retry guard",
            claimed_severity: "high",
            evidence: "   ",
        },
        Some("k"),
        &post,
    )
    .expect("stage A verdict needs no API");
    assert_eq!(verdict, SeverityVerdict::Fabricated);

    let verdict = ask_severity(
        &SeverityQuestion {
            id: "F-3",
            declaration: "",
            claimed_severity: "high",
            evidence: "some quote",
        },
        Some("k"),
        &post,
    )
    .expect("stage A verdict needs no API");
    assert_eq!(verdict, SeverityVerdict::Fabricated);

    let verdict = severity_question("F-4", "a claim", "high", "").expect("stage A verdict");
    assert_eq!(verdict, SeverityVerdict::Fabricated);

    assert_eq!(calls.get(), 0, "Stage A must never call the API");
}

#[test]
fn old_run_file_without_degraded_loads() {
    let yml = "\
run_id: old-run
pipeline: tdd-ro5
topic: legacy
created_at: '2026-01-01T00:00:00Z'
current_step: 1
";
    let run: PipelineRun = serde_yml::from_str(yml).expect("old run file must load");
    assert_eq!(run.run_id, "old-run");
    assert!(run.degraded.is_none(), "absent field defaults to None");
}

#[test]
fn degraded_flag_round_trips_through_run_yml() {
    let mut run = run();
    mark_degraded(&mut run, "TypeSafe API returned HTTP 503");
    let yml = serde_yml::to_string(&run).expect("serialise run");
    assert!(yml.contains("degraded"), "flag must persist in the yml");

    let back: PipelineRun = serde_yml::from_str(&yml).expect("reload run");
    let flag = back.degraded.expect("flag survives the round-trip");
    assert_eq!(flag.reason, "TypeSafe API returned HTTP 503");
    assert_eq!(flag.at, run.degraded.as_ref().unwrap().at);
}

#[test]
fn current_payload_carries_degraded_line() {
    let dir = tempfile::tempdir().expect("tempdir");
    let runs = dir.path().join(".wai/pipeline-runs");
    let defs = dir.path().join(".wai/resources/pipelines");
    fs::create_dir_all(&runs).unwrap();
    fs::create_dir_all(&defs).unwrap();

    let mut run = run();
    run.run_id = "cur-1".to_string();
    mark_degraded(&mut run, "TYPESAFE_API_KEY is not set");
    fs::write(runs.join("cur-1.yml"), serde_yml::to_string(&run).unwrap()).unwrap();
    fs::write(
        defs.join("tdd.toml"),
        "[pipeline]\nname = \"tdd\"\ndescription = \"t\"\n\n[[steps]]\nid = \"s1\"\nprompt = \"p {topic}\"\n",
    )
    .unwrap();

    unsafe { std::env::set_var("WAI_PIPELINE_RUN", "cur-1") };
    let status = pipeline_current_status(dir.path());
    unsafe { std::env::remove_var("WAI_PIPELINE_RUN") };
    let status = status
        .expect("current status resolves")
        .expect("run is active");

    assert_eq!(
        status.degraded.as_deref(),
        Some("TYPESAFE_API_KEY is not set"),
        "current must surface the DEGRADED reason"
    );
}
