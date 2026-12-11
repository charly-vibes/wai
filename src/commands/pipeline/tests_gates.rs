//! Unit tests for gate evaluation, metadata parsing, and validate_pipeline.

use crate::commands::pipeline::definition::{load_pipeline_toml, validate_pipeline};
use crate::commands::pipeline::gates::evaluate_gates;
use crate::commands::pipeline::gates::format_gate_summary;

use crate::commands::pipeline::model::CoverageGate;
use crate::commands::pipeline::model::{
    ApprovalGate, OracleGate, PipelineDefinition, PipelineMetadataSection, PipelineRun,
    ProceduralGate, StructuralGate, ValidationLevel, VerifyGate,
};
use crate::commands::pipeline::{PipelineStep, StepGate};
use crate::pipeline_spawn::{SpawnCheckpoint, SpawnTie};
use std::collections::HashMap;
use std::io::Write;
use tempfile::NamedTempFile;

fn write_toml(content: &str) -> NamedTempFile {
    let mut f = NamedTempFile::new().expect("create tempfile");
    f.write_all(content.as_bytes()).expect("write toml");
    f
}

/// Helper: the plain run most gate tests evaluate against.
fn simple_run(approvals: HashMap<String, String>) -> PipelineRun {
    PipelineRun {
        run_id: "test-run".to_string(),
        pipeline: "test".to_string(),
        topic: "topic".to_string(),
        created_at: "2026-04-02T00:00:00Z".to_string(),
        current_step: 0,
        approvals,
        epic: None,
        child_issues: Vec::new(),
        child_runs: Vec::new(),
        handoff_artifact: None,
        bypasses: Vec::new(),
        degraded: None,
    }
}

/// Helper: a step with the given id and gate.
fn step_with(id: &str, gate: StepGate) -> PipelineStep {
    PipelineStep {
        id: id.to_string(),
        prompt: "test".to_string(),
        gate: Some(gate),
        lock: false,
    }
}

/// Helper: evaluate `gate` for `step`/`run` in a fresh tempdir.
fn gate_failures(gate: &StepGate, step: &PipelineStep, run: &PipelineRun) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let def = PipelineDefinition {
        name: "test".to_string(),
        description: None,
        steps: vec![step.clone()],
        metadata: None,
    };
    evaluate_gates(gate, step, run, &def, dir.path()).unwrap()
}

// ── gate evaluation ──────────────────────────────────────────────────

#[test]
fn structural_gate_fails_on_missing_artifacts() {
    let gate = StepGate {
        structural: Some(StructuralGate {
            min_artifacts: 1,
            types: vec!["research".to_string()],
        }),
        ..Default::default()
    };
    let step = step_with("gen", gate.clone());
    let failures = gate_failures(&gate, &step, &simple_run(HashMap::new()));
    assert!(!failures.is_empty());
    assert!(
        failures[0].contains("requires at least 1"),
        "got: {}",
        failures[0]
    );
}

#[test]
fn approval_gate_fails_when_not_approved() {
    let gate = StepGate {
        approval: Some(ApprovalGate {
            required: true,
            message: Some("Please review.".to_string()),
        }),
        ..Default::default()
    };
    let step = step_with("review-step", gate.clone());
    let failures = gate_failures(&gate, &step, &simple_run(HashMap::new()));
    assert!(!failures.is_empty());
    assert!(
        failures[0].contains("Please review."),
        "got: {}",
        failures[0]
    );
}

#[test]
fn approval_gate_passes_when_approved() {
    let gate = StepGate {
        approval: Some(ApprovalGate {
            required: true,
            message: None,
        }),
        ..Default::default()
    };
    let step = step_with("review-step", gate.clone());
    let mut approvals = HashMap::new();
    approvals.insert(
        "review-step".to_string(),
        "2099-01-01T00:00:00Z".to_string(),
    );
    let failures = gate_failures(&gate, &step, &simple_run(approvals));
    assert!(
        failures.is_empty(),
        "expected no failures, got: {:?}",
        failures
    );
}

// ── pipeline metadata parsing ──────────────────────────────────────

#[test]
fn load_pipeline_toml_with_metadata() {
    let toml = r#"
[pipeline]
name = "research"
description = "Research workflow"

[pipeline.metadata]
when = "Frontier-level research requiring systematic validation"
skills = ["design-practice", "ro5"]

[[steps]]
id = "start"
prompt = "Start {topic}."
"#;
    let f = write_toml(toml);
    let def = load_pipeline_toml(f.path()).expect("should parse pipeline with metadata");
    let meta = def.metadata.as_ref().expect("should have metadata");
    assert_eq!(
        meta.when.as_deref(),
        Some("Frontier-level research requiring systematic validation")
    );
    assert_eq!(meta.skills, vec!["design-practice", "ro5"]);
}

#[test]
fn load_pipeline_toml_without_metadata() {
    let toml = r#"
[pipeline]
name = "simple"

[[steps]]
id = "go"
prompt = "Do {topic}."
"#;
    let f = write_toml(toml);
    let def = load_pipeline_toml(f.path()).expect("should parse pipeline without metadata");
    assert!(def.metadata.is_none());
}

#[test]
fn load_pipeline_toml_metadata_partial() {
    let toml = r#"
[pipeline]
name = "partial"

[pipeline.metadata]
when = "Only when needed"

[[steps]]
id = "go"
prompt = "Do {topic}."
"#;
    let f = write_toml(toml);
    let def = load_pipeline_toml(f.path()).expect("should parse partial metadata");
    let meta = def.metadata.as_ref().expect("should have metadata");
    assert_eq!(meta.when.as_deref(), Some("Only when needed"));
    assert!(meta.skills.is_empty());
}

#[test]
fn no_gates_means_no_failures() {
    let gate = StepGate::default();
    let step = step_with("free", gate.clone());
    let failures = gate_failures(&gate, &step, &simple_run(HashMap::new()));
    assert!(failures.is_empty());
}

// ── validate_pipeline ─────────────────────────────────────────────────

#[test]
fn validate_warns_on_missing_metadata() {
    let def = PipelineDefinition {
        name: "test".to_string(),
        description: None,
        steps: vec![PipelineStep {
            id: "go".to_string(),
            prompt: "test".to_string(),
            gate: None,
            lock: false,
        }],
        metadata: None,
    };
    let dir = tempfile::tempdir().unwrap();
    let issues = validate_pipeline(&def, dir.path());
    assert!(
        issues
            .iter()
            .any(|i| i.level == ValidationLevel::Warn && i.message.contains("metadata")),
        "expected warning about missing metadata"
    );
}

#[test]
fn validate_no_warning_with_metadata() {
    let def = PipelineDefinition {
        name: "test".to_string(),
        description: None,
        steps: vec![PipelineStep {
            id: "go".to_string(),
            prompt: "test".to_string(),
            gate: None,
            lock: false,
        }],
        metadata: Some(PipelineMetadataSection {
            when: Some("When needed".to_string()),
            skills: vec![],
        }),
    };
    let dir = tempfile::tempdir().unwrap();
    let issues = validate_pipeline(&def, dir.path());
    assert!(
        !issues.iter().any(|i| i.message.contains("metadata")),
        "should not warn about metadata when present"
    );
}

#[test]
fn validate_warns_on_missing_oracle() {
    let def = PipelineDefinition {
        name: "test".to_string(),
        description: None,
        steps: vec![PipelineStep {
            id: "check".to_string(),
            prompt: "check".to_string(),
            gate: Some(StepGate {
                oracles: vec![OracleGate {
                    name: "nonexistent-oracle".to_string(),
                    command: None,
                    description: None,
                    timeout: None,
                    scope: None,
                }],
                ..Default::default()
            }),
            lock: false,
        }],
        metadata: Some(PipelineMetadataSection::default()),
    };
    let dir = tempfile::tempdir().unwrap();
    let issues = validate_pipeline(&def, dir.path());
    assert!(
        issues
            .iter()
            .any(|i| i.level == ValidationLevel::Warn && i.message.contains("nonexistent-oracle")),
        "expected warning about missing oracle"
    );
}

#[test]
fn validate_skips_oracle_with_explicit_command() {
    let def = PipelineDefinition {
        name: "test".to_string(),
        description: None,
        steps: vec![PipelineStep {
            id: "check".to_string(),
            prompt: "check".to_string(),
            gate: Some(StepGate {
                oracles: vec![OracleGate {
                    name: "custom".to_string(),
                    command: Some("python check.py".to_string()),
                    description: None,
                    timeout: None,
                    scope: None,
                }],
                ..Default::default()
            }),
            lock: false,
        }],
        metadata: Some(PipelineMetadataSection::default()),
    };
    let dir = tempfile::tempdir().unwrap();
    let issues = validate_pipeline(&def, dir.path());
    assert!(
        !issues.iter().any(|i| i.message.contains("custom")),
        "should not warn about oracle with explicit command"
    );
}

// ── validate lock-without-gate ───────────────────────────────────────

#[test]
fn validate_warns_lock_true_no_gate() {
    let def = PipelineDefinition {
        name: "test".to_string(),
        description: None,
        steps: vec![PipelineStep {
            id: "locked-step".to_string(),
            prompt: "do work".to_string(),
            gate: None,
            lock: true,
        }],
        metadata: Some(PipelineMetadataSection::default()),
    };
    let dir = tempfile::tempdir().unwrap();
    let issues = validate_pipeline(&def, dir.path());
    assert!(
        issues.iter().any(|i| i.level == ValidationLevel::Warn
            && i.message.contains("locked-step")
            && i.message.contains("lock = true but no gate")),
        "expected warning about lock without gate, got: {:?}",
        issues
    );
}

#[test]
fn validate_no_warning_lock_true_with_gate() {
    let def = PipelineDefinition {
        name: "test".to_string(),
        description: None,
        steps: vec![PipelineStep {
            id: "gated-step".to_string(),
            prompt: "do work".to_string(),
            gate: Some(StepGate {
                structural: Some(StructuralGate {
                    min_artifacts: 1,
                    types: vec![],
                }),
                ..Default::default()
            }),
            lock: true,
        }],
        metadata: Some(PipelineMetadataSection::default()),
    };
    let dir = tempfile::tempdir().unwrap();
    let issues = validate_pipeline(&def, dir.path());
    assert!(
        !issues
            .iter()
            .any(|i| i.message.contains("lock = true but no gate")),
        "should not warn when gate is present, got: {:?}",
        issues
    );
}

#[test]
fn validate_no_warning_lock_false_no_gate() {
    let def = PipelineDefinition {
        name: "test".to_string(),
        description: None,
        steps: vec![PipelineStep {
            id: "unlocked-step".to_string(),
            prompt: "do work".to_string(),
            gate: None,
            lock: false,
        }],
        metadata: Some(PipelineMetadataSection::default()),
    };
    let dir = tempfile::tempdir().unwrap();
    let issues = validate_pipeline(&def, dir.path());
    assert!(
        !issues
            .iter()
            .any(|i| i.message.contains("lock = true but no gate")),
        "should not warn when lock is false, got: {:?}",
        issues
    );
}

// ── format_gate_summary ───────────────────────────────────────────────

#[test]
fn format_gate_summary_none_gate() {
    assert_eq!(format_gate_summary(&None), "");
}

#[test]
fn format_gate_summary_empty_gate() {
    let gate = StepGate::default();
    assert_eq!(format_gate_summary(&Some(gate)), "");
}

#[test]
fn format_gate_summary_structural_only() {
    let gate = StepGate {
        structural: Some(StructuralGate {
            min_artifacts: 1,
            types: vec![],
        }),
        ..Default::default()
    };
    assert_eq!(format_gate_summary(&Some(gate)), "[structural]");
}

#[test]
fn format_gate_summary_all_tiers() {
    let gate = StepGate {
        structural: Some(StructuralGate {
            min_artifacts: 1,
            types: vec![],
        }),
        procedural: Some(ProceduralGate {
            require_review: true,
            review_types: vec![],
            max_critical: None,
            max_high: None,
            require_distinct_tester: None,
            ..Default::default()
        }),
        coverage: Some(CoverageGate {
            require_input_manifest: true,
        }),
        verify: Some(VerifyGate {
            skip_ledger: true,
            ..Default::default()
        }),
        oracles: vec![OracleGate {
            name: "check".to_string(),
            command: None,
            description: None,
            timeout: None,
            scope: None,
        }],
        approval: Some(ApprovalGate {
            required: true,
            message: None,
        }),
    };
    assert_eq!(
        format_gate_summary(&Some(gate)),
        "[structural + procedural + skip-ledger + coverage + oracle + approval]"
    );
}

// ── distinct-tester gate (wai-2how) ─────────────────────────────────

/// Helper: build a run for distinct-tester tests.
fn tester_run() -> PipelineRun {
    PipelineRun {
        run_id: "test-run".to_string(),
        pipeline: "tdd-ro5".to_string(),
        topic: "topic".to_string(),
        created_at: "2026-12-01T00:00:00Z".to_string(),
        current_step: 0,
        approvals: HashMap::new(),
        epic: None,
        child_issues: Vec::new(),
        child_runs: Vec::new(),
        handoff_artifact: None,
        bypasses: Vec::new(),
        degraded: None,
    }
}

/// Helper: build a step gated on the distinct-tester knob.
fn tester_step() -> PipelineStep {
    let gate = StepGate {
        procedural: Some(ProceduralGate {
            require_review: false,
            review_types: Vec::new(),
            max_critical: None,
            max_high: None,
            require_distinct_tester: Some(true),
            ..Default::default()
        }),
        ..Default::default()
    };
    PipelineStep {
        id: "green".to_string(),
        prompt: "test".to_string(),
        gate: Some(gate.clone()),
        lock: false,
    }
}

/// Helper: write a checkpoint into the canonical spawns dir for `root`.
pub(super) fn write_checkpoint(root: &std::path::Path, name: &str, cp: &SpawnCheckpoint) {
    let dir = root.join(".wai/pipeline-runs/spawns");
    std::fs::create_dir_all(&dir).unwrap();
    cp.save(&dir.join(format!("{name}.json"))).unwrap();
}

/// Helper: a checkpoint with the given identity (lane/run/step unset).
pub(super) fn checkpoint(session: &str, prompt: &str, lane: Option<&str>) -> SpawnCheckpoint {
    SpawnCheckpoint {
        session: session.to_string(),
        pid: 12345,
        log_path: "/tmp/log".to_string(),
        prompt: prompt.to_string(),
        budget_minutes: 5,
        started_at: "2026-12-01T00:00:00Z".to_string(),
        tie: SpawnTie {
            lane: lane.map(|s| s.to_string()),
            run_id: None,
            step_id: None,
            model: None,
        },
    }
}

/// Helper: tie a checkpoint to a run and step (chainable).
pub(super) fn tied(mut cp: SpawnCheckpoint, run_id: &str, step_id: &str) -> SpawnCheckpoint {
    cp.tie.run_id = Some(run_id.to_string());
    cp.tie.step_id = Some(step_id.to_string());
    cp
}

fn tester_def(step: &PipelineStep) -> PipelineDefinition {
    PipelineDefinition {
        name: "tdd-ro5".to_string(),
        description: None,
        steps: vec![step.clone()],
        metadata: None,
    }
}

#[test]
fn distinct_tester_gate_fails_without_test_checkpoint() {
    let run = tester_run();
    let step = tester_step();
    let def = tester_def(&step);
    let dir = tempfile::tempdir().unwrap();
    write_checkpoint(
        dir.path(),
        "edit-lane",
        &tied(
            checkpoint("subagent:wai-2how:edit", "editor brief", Some("edit")),
            "test-run",
            "green",
        ),
    );
    let failures =
        evaluate_gates(step.gate.as_ref().unwrap(), &step, &run, &def, dir.path()).unwrap();
    assert!(
        !failures.is_empty()
            && failures
                .iter()
                .any(|f| f.contains("no distinct tester") && f.contains("lane")),
        "got: {failures:?}"
    );
}

#[test]
fn distinct_tester_gate_passes_with_distinct_tester() {
    let run = tester_run();
    let step = tester_step();
    let def = tester_def(&step);
    let dir = tempfile::tempdir().unwrap();
    write_checkpoint(
        dir.path(),
        "edit-lane",
        &tied(
            checkpoint(
                "subagent:wai-2how:edit",
                "editor brief with reasoning",
                Some("edit"),
            ),
            "test-run",
            "green",
        ),
    );
    write_checkpoint(
        dir.path(),
        "test-lane",
        &tied(
            checkpoint(
                "subagent:wai-2how:test",
                "run cargo test on the diff at diff.patch",
                Some("test"),
            ),
            "test-run",
            "green",
        ),
    );
    let failures =
        evaluate_gates(step.gate.as_ref().unwrap(), &step, &run, &def, dir.path()).unwrap();
    assert!(failures.is_empty(), "got: {failures:?}");
}

#[test]
fn distinct_tester_gate_fails_on_shared_session() {
    let run = tester_run();
    let step = tester_step();
    let def = tester_def(&step);
    let dir = tempfile::tempdir().unwrap();
    // Editor and tester lanes must never share a session name.
    write_checkpoint(
        dir.path(),
        "edit-lane",
        &tied(
            checkpoint("subagent:wai-2how:shared", "editor brief", Some("edit")),
            "test-run",
            "green",
        ),
    );
    write_checkpoint(
        dir.path(),
        "test-lane",
        &tied(
            checkpoint("subagent:wai-2how:shared", "tester brief", Some("test")),
            "test-run",
            "green",
        ),
    );
    let failures =
        evaluate_gates(step.gate.as_ref().unwrap(), &step, &run, &def, dir.path()).unwrap();
    assert!(
        !failures.is_empty()
            && failures
                .iter()
                .any(|f| f.contains("same session") || f.contains("editor lane")),
        "got: {failures:?}"
    );
}

#[test]
fn distinct_tester_gate_fails_on_contaminated_brief() {
    let run = tester_run();
    let step = tester_step();
    let def = tester_def(&step);
    let dir = tempfile::tempdir().unwrap();
    let editor_prompt = "editor brief: implement the gate, here is my reasoning ...";
    write_checkpoint(
        dir.path(),
        "edit-lane",
        &tied(
            checkpoint("subagent:wai-2how:edit", editor_prompt, Some("edit")),
            "test-run",
            "green",
        ),
    );
    // Tester brief must not embed the editor's brief verbatim.
    write_checkpoint(
        dir.path(),
        "test-lane",
        &tied(
            checkpoint(
                "subagent:wai-2how:test",
                &format!("test the diff; context: {editor_prompt}"),
                Some("test"),
            ),
            "test-run",
            "green",
        ),
    );
    let failures =
        evaluate_gates(step.gate.as_ref().unwrap(), &step, &run, &def, dir.path()).unwrap();
    assert!(
        !failures.is_empty()
            && failures
                .iter()
                .any(|f| f.contains("editor context") || f.contains("brief")),
        "got: {failures:?}"
    );
}

#[test]
fn distinct_tester_gate_fails_on_legacy_checkpoint_without_lane() {
    let run = tester_run();
    let step = tester_step();
    let def = tester_def(&step);
    let dir = tempfile::tempdir().unwrap();
    // A lane-less checkpoint tied to THIS run cannot prove who produced
    // the pass (spawns from other runs are out of scope).
    write_checkpoint(
        dir.path(),
        "old-spawn",
        &tied(
            checkpoint("subagent:old", "some prompt", None),
            "test-run",
            "green",
        ),
    );
    let failures =
        evaluate_gates(step.gate.as_ref().unwrap(), &step, &run, &def, dir.path()).unwrap();
    assert!(
        !failures.is_empty() && failures.iter().any(|f| f.contains("--lane")),
        "got: {failures:?}"
    );
}

#[test]
fn distinct_tester_gate_hints_at_missing_step_stamp() {
    let run = tester_run();
    let step = tester_step();
    let def = tester_def(&step);
    let dir = tempfile::tempdir().unwrap();
    // A lane=test checkpoint tied to the run but stamped WITHOUT a step
    // (the run definition was unreadable at spawn time) must produce a
    // failure naming the step-stamp gap, not a bare "no distinct tester".
    let mut cp = checkpoint("subagent:x:test", "tester brief", Some("test"));
    cp.tie.run_id = Some("test-run".to_string());
    write_checkpoint(dir.path(), "test-lane", &cp);
    let failures =
        evaluate_gates(step.gate.as_ref().unwrap(), &step, &run, &def, dir.path()).unwrap();
    assert!(
        !failures.is_empty() && failures.iter().any(|f| f.contains("step stamp")),
        "got: {failures:?}"
    );
}

#[test]
fn distinct_tester_gate_ignores_checkpoints_from_other_runs_or_steps() {
    let run = tester_run();
    let step = tester_step();
    let def = tester_def(&step);
    let dir = tempfile::tempdir().unwrap();
    // A test-lane checkpoint tied to a different run/step does not satisfy
    // this step's gate.
    write_checkpoint(
        dir.path(),
        "other-run",
        &tied(
            checkpoint("subagent:other:test", "tester brief", Some("test")),
            "other-run",
            "green",
        ),
    );
    let failures =
        evaluate_gates(step.gate.as_ref().unwrap(), &step, &run, &def, dir.path()).unwrap();
    assert!(
        !failures.is_empty() && failures.iter().any(|f| f.contains("no distinct tester")),
        "got: {failures:?}"
    );
}

#[test]
fn format_gate_summary_renders_distinct_tester() {
    let gate = StepGate {
        procedural: Some(ProceduralGate {
            require_distinct_tester: Some(true),
            ..Default::default()
        }),
        ..Default::default()
    };
    let summary = format_gate_summary(&Some(gate));
    assert!(
        summary.contains("distinct-tester") || summary.contains("require_distinct_tester"),
        "got: {summary}"
    );
}

// ── step-review / resolved-review procedural gates (wai-vqd8.26) ─────

/// Helper: a run for review-gate tests.
pub(super) fn review_run() -> PipelineRun {
    tester_run()
}

/// Helper: a step with the given id and procedural gate.
pub(super) fn review_step(id: &str, pg: ProceduralGate) -> PipelineStep {
    PipelineStep {
        id: id.to_string(),
        prompt: "test".to_string(),
        gate: Some(StepGate {
            procedural: Some(pg),
            ..Default::default()
        }),
        lock: false,
    }
}

/// Helper: a step with the given id and verify gate.
pub(super) fn verify_step(id: &str, vg: VerifyGate) -> PipelineStep {
    PipelineStep {
        id: id.to_string(),
        prompt: "test".to_string(),
        gate: Some(StepGate {
            verify: Some(vg),
            ..Default::default()
        }),
        lock: false,
    }
}

/// Helper: evaluate gates for `step`/`run` in a fresh tempdir.
pub(super) fn review_failures(
    step: &PipelineStep,
    run: &PipelineRun,
    dir: &tempfile::TempDir,
) -> Vec<String> {
    let def = PipelineDefinition {
        name: run.pipeline.clone(),
        description: None,
        steps: vec![step.clone()],
        metadata: None,
    };
    evaluate_gates(step.gate.as_ref().unwrap(), step, run, &def, dir.path()).unwrap()
}

/// Helper: write a review artifact into `<root>/projects/<proj>/reviews/`.
pub(super) fn write_review(dir: &tempfile::TempDir, filename: &str, frontmatter: &str) {
    write_artifact(
        dir,
        "reviews",
        filename,
        &format!("---\n{frontmatter}\n---\n\nbody\n"),
    );
}

/// Helper: write a review artifact with a custom body.
pub(super) fn write_review_body(
    dir: &tempfile::TempDir,
    filename: &str,
    frontmatter: &str,
    body: &str,
) {
    write_artifact(
        dir,
        "reviews",
        filename,
        &format!("---\n{frontmatter}\n---\n\n{body}\n"),
    );
}

/// Helper: write an artifact with verbatim content into
/// `<root>/projects/<proj>/<subdir>/`.
pub(super) fn write_artifact(dir: &tempfile::TempDir, subdir: &str, filename: &str, content: &str) {
    let target = dir
        .path()
        .join(crate::config::projects_dir(dir.path()).join("proj"))
        .join(subdir);
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join(filename), content).unwrap();
}

pub(super) fn run_step_tags(step_id: &str) -> String {
    format!("tags: [pipeline-run:test-run, pipeline-step:{step_id}]")
}

#[test]
fn require_review_same_step_still_passes() {
    // Legacy semantics unchanged: a reviewable artifact produced on the same
    // step with a matching review and declared severity passes.
    let step = review_step(
        "green",
        ProceduralGate {
            require_review: true,
            max_critical: Some(0),
            ..Default::default()
        },
    );
    let dir = tempfile::tempdir().unwrap();
    write_review(
        &dir,
        "green.md",
        "tags: [pipeline-run:test-run, pipeline-step:green]\nreviews: impl.md\nseverity: {critical: 0, high: 0}",
    );
    let designs = dir
        .path()
        .join(crate::config::projects_dir(dir.path()).join("proj"))
        .join("designs");
    std::fs::create_dir_all(&designs).unwrap();
    std::fs::write(
        designs.join("impl.md"),
        format!("---\n{}\n---\n\nbody\n", run_step_tags("green")),
    )
    .unwrap();
    let failures = review_failures(&step, &review_run(), &dir);
    assert!(failures.is_empty(), "got: {failures:?}");
}

// ── skip-ledger gate (wai-vqd8.24) ──────────────────────────────────

/// Helper: run a git command in `root`, asserting success.
fn git(root: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Helper: tempdir git repo whose committed source file now carries
/// `marker` in the working tree (the run's diff), with an optional beads
/// ledger containing ticket wai-abc; returns the skip-ledger gate failures.
fn skip_case(marker_rel: &str, marker: &str, with_ledger: bool) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.email", "t@t"]);
    git(root, &["config", "user.name", "t"]);
    git(root, &["config", "commit.gpgsign", "false"]);
    let path = root.join(marker_rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "").unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    std::fs::write(&path, marker).unwrap();
    if with_ledger {
        let beads = root.join(".beads");
        std::fs::create_dir_all(&beads).unwrap();
        std::fs::write(beads.join("issues.jsonl"), "{\"id\":\"wai-abc\"}\n").unwrap();
    }
    let step = verify_step(
        "green",
        VerifyGate {
            skip_ledger: true,
            ..Default::default()
        },
    );
    review_failures(&step, &review_run(), &dir)
}

#[test]
fn skip_added_without_ticket_id_fails() {
    let failures = skip_case("src/lib.rs", "#[ignore]\n#[test]\nfn t() {}\n", false);
    assert!(
        failures.iter().any(|f| f.contains("src/lib.rs:1")),
        "got: {failures:?}"
    );
}

#[test]
fn pytest_skip_marker_requires_annotation() {
    let marker = "import pytest\n\n@pytest.mark.skip(reason=\"later\")\ndef test_x():\n    pass\n";
    let failures = skip_case("tests/x_test.py", marker, false);
    assert!(
        failures.iter().any(|f| f.contains("tests/x_test.py:3")),
        "got: {failures:?}"
    );
}

#[test]
fn jest_skip_marker_requires_annotation() {
    let failures = skip_case("src/app.test.ts", "it.skip('later', () => {});\n", false);
    assert!(
        failures.iter().any(|f| f.contains("src/app.test.ts:1")),
        "got: {failures:?}"
    );
}

#[test]
fn julia_test_skip_marker_requires_annotation() {
    let failures = skip_case("test/runtests.jl", "@test_skip broken()\n", false);
    assert!(
        failures.iter().any(|f| f.contains("test/runtests.jl:1")),
        "got: {failures:?}"
    );
}

#[test]
fn annotated_skip_within_window_passes() {
    // Annotation lives 3 lines BELOW the marker: inside the annotation window.
    let marker = "#[ignore]\n#[test]\nfn t() {}\n// ticket:wai-abc until:2099-12-31\n";
    let failures = skip_case("src/lib.rs", marker, true);
    assert!(failures.is_empty(), "got: {failures:?}");
}

#[test]
fn skip_ticket_unknown_to_beads_fails() {
    let marker = "#[ignore] // ticket:wai-zzz until:2099-12-31\n#[test]\nfn t() {}\n";
    let failures = skip_case("src/lib.rs", marker, false);
    assert!(
        failures.iter().any(|f| f.contains("wai-zzz")),
        "got: {failures:?}"
    );
}

#[test]
fn expired_skip_annotation_fails() {
    let marker = "#[ignore] // ticket:wai-abc until:2020-01-01\n#[test]\nfn t() {}\n";
    let failures = skip_case("src/lib.rs", marker, true);
    assert!(
        failures.iter().any(|f| f.contains("expired")),
        "got: {failures:?}"
    );
}
