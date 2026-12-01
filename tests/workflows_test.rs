use assert_cmd::Command;
use chrono::{Duration, Utc};
use std::fs;
use tempfile::TempDir;
use wai::state::Phase;
use wai::workflows::{ProjectContext, WorkflowPattern, detect_patterns, scan_project};

// ─── detect_patterns unit tests ──────────────────────────────────────────────

fn ctx(phase: Phase, counts: [usize; 3]) -> ProjectContext {
    ProjectContext {
        name: "test".to_string(),
        phase,
        phase_started: Utc::now(),
        research_count: counts[0],
        plan_count: counts[1],
        design_count: counts[2],
        handoff_count: 0,
    }
}

#[test]
fn new_project_at_zero_artifacts_in_research() {
    let detections = detect_patterns(&ctx(Phase::Research, [0, 0, 0]));
    assert_eq!(detections.len(), 1);
    assert_eq!(detections[0].pattern, WorkflowPattern::NewProject);
}

#[test]
fn new_project_suggests_add_research() {
    let detections = detect_patterns(&ctx(Phase::Research, [0, 0, 0]));
    let cmds: Vec<_> = detections[0]
        .suggestions
        .iter()
        .map(|s| s.command.as_str())
        .collect();
    assert!(
        cmds.iter().any(|c| c.contains("add research")),
        "new project should suggest adding research"
    );
}

#[test]
fn minimal_research_at_one_artifact() {
    let detections = detect_patterns(&ctx(Phase::Research, [1, 0, 0]));
    assert_eq!(detections.len(), 1);
    assert_eq!(detections[0].pattern, WorkflowPattern::ResearchPhaseMinimal);
}

#[test]
fn research_threshold_triggers_advance_at_two_and_three() {
    // threshold is >= 2, so both 2 and 3 artifacts suggest advancing to design
    for artifacts in [2usize, 3] {
        let detections = detect_patterns(&ctx(Phase::Research, [artifacts, 0, 0]));
        assert_eq!(detections.len(), 1);
        assert_eq!(
            detections[0].pattern,
            WorkflowPattern::ResearchReadyToAdvance,
            "{artifacts} research artifacts should trigger ResearchReadyToAdvance"
        );
    }
}

#[test]
fn ready_to_implement_requires_design_artifact() {
    // design phase with design artifact → ReadyToImplement
    let with_design = detect_patterns(&ctx(Phase::Design, [2, 0, 1]));
    assert!(
        with_design
            .iter()
            .any(|d| d.pattern == WorkflowPattern::ReadyToImplement),
        "should suggest ReadyToImplement when design artifact exists"
    );
    // design phase but no design artifacts → no ReadyToImplement
    let without = detect_patterns(&ctx(Phase::Design, [2, 1, 0]));
    assert!(
        !without
            .iter()
            .any(|d| d.pattern == WorkflowPattern::ReadyToImplement),
        "should not suggest ReadyToImplement with no design artifacts"
    );
}

#[test]
fn implement_phase_active_always_detected() {
    let detections = detect_patterns(&ctx(Phase::Implement, [3, 2, 1]));
    assert!(
        detections
            .iter()
            .any(|d| d.pattern == WorkflowPattern::ImplementPhaseActive),
        "ImplementPhaseActive should always be detected in implement phase"
    );
}

#[test]
fn needs_research_depends_on_research_presence() {
    let fires = detect_patterns(&ctx(Phase::Plan, [0, 1, 0]));
    assert!(
        fires
            .iter()
            .any(|d| d.pattern == WorkflowPattern::NeedsResearch),
        "NeedsResearch should fire when in plan phase with no research"
    );
    let quiet = detect_patterns(&ctx(Phase::Plan, [2, 1, 0]));
    assert!(
        !quiet
            .iter()
            .any(|d| d.pattern == WorkflowPattern::NeedsResearch),
        "NeedsResearch should not fire when research is present"
    );
}

#[test]
fn review_and_archive_phases_produce_no_patterns() {
    for (phase, label) in [(Phase::Review, "review"), (Phase::Archive, "archive")] {
        let detections = detect_patterns(&ctx(phase, [5, 3, 2]));
        assert!(
            detections.is_empty(),
            "{label} phase should produce no workflow patterns"
        );
    }
}

// ─── suggestion relevance ─────────────────────────────────────────────────────

#[test]
fn research_ready_to_advance_suggests_design_phase() {
    let detections = detect_patterns(&ctx(Phase::Research, [5, 0, 0]));
    let d = detections
        .iter()
        .find(|d| d.pattern == WorkflowPattern::ResearchReadyToAdvance)
        .unwrap_or_else(|| panic!("ResearchReadyToAdvance should be present"));

    assert!(
        d.suggestions.iter().any(|s| s.command.contains("design")),
        "advance suggestion should reference design phase"
    );
}

#[test]
fn implement_phase_suggestions_include_status_check() {
    let detections = detect_patterns(&ctx(Phase::Implement, [2, 1, 1]));
    let d = detections
        .iter()
        .find(|d| d.pattern == WorkflowPattern::ImplementPhaseActive)
        .unwrap_or_else(|| panic!("ImplementPhaseActive should be present"));

    assert!(
        d.suggestions.iter().any(|s| s.command.contains("status")),
        "implement phase should suggest wai status"
    );
}

// ─── scan_project filesystem integration ─────────────────────────────────────

#[allow(deprecated)]
fn wai_cmd(dir: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("wai").unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    cmd.current_dir(dir);
    cmd.env("NO_COLOR", "1");
    // Update notice off in tests: existing assertions expect quiet stderr and
    // must not depend on real ~/.cache state (wai-r3p0 tidy).
    cmd.env("GENESIS_NO_UPDATE_CHECK", "1");
    cmd
}

fn init_and_create(dir: &std::path::Path, project: &str) {
    let out = wai_cmd(dir)
        .args(["init", "--name", "test-ws"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());
    let out = wai_cmd(dir)
        .args(["new", "project", project])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());
}

#[test]
fn scan_project_returns_none_for_missing_project() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    let result = scan_project(tmp.path(), "nonexistent");
    assert!(
        result.is_none(),
        "scan_project should return None for missing project"
    );
}

#[test]
fn scan_project_counts_research_artifacts() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_and_create(tmp.path(), "myproj");

    // Write two research artifacts directly
    let research_dir = tmp.path().join(".wai/projects/myproj/research");
    fs::write(research_dir.join("2026-01-01-first.md"), "First note")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(research_dir.join("2026-01-02-second.md"), "Second note")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let ctx =
        scan_project(tmp.path(), "myproj").unwrap_or_else(|| panic!("scan_project should succeed"));
    assert_eq!(ctx.research_count, 2, "should count 2 research artifacts");
    assert_eq!(ctx.plan_count, 0);
    assert_eq!(ctx.design_count, 0);
}

#[test]
fn scan_project_detects_correct_phase() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_and_create(tmp.path(), "phased");

    // Advance to design phase via CLI
    let out = wai_cmd(tmp.path())
        .args(["phase", "set", "design"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    let ctx =
        scan_project(tmp.path(), "phased").unwrap_or_else(|| panic!("scan_project should succeed"));
    assert_eq!(ctx.phase, Phase::Design);
}

#[test]
fn scan_then_detect_gives_correct_workflow_pattern() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_and_create(tmp.path(), "workflow-proj");

    // Add 3 research artifacts to trigger ResearchReadyToAdvance
    for i in 1..=3 {
        let research_dir = tmp.path().join(".wai/projects/workflow-proj/research");
        fs::write(
            research_dir.join(format!("2026-01-0{}-note.md", i)),
            format!("Research note {}", i),
        )
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    }

    let ctx = scan_project(tmp.path(), "workflow-proj")
        .unwrap_or_else(|| panic!("scan_project should succeed"));
    let detections = detect_patterns(&ctx);

    assert!(
        detections
            .iter()
            .any(|d| d.pattern == WorkflowPattern::ResearchReadyToAdvance),
        "should detect ResearchReadyToAdvance after 3 research artifacts"
    );
}

// ─── lifecycle completion pattern tests ───────────────────────────────────────

fn stale_ctx(phase: Phase, days_old: i64) -> ProjectContext {
    ProjectContext {
        name: "test".to_string(),
        phase,
        phase_started: Utc::now() - Duration::days(days_old),
        research_count: 2,
        plan_count: 1,
        design_count: 1,
        handoff_count: 0,
    }
}

#[test]
fn stale_phase_threshold_and_archive_exemption() {
    let stale = detect_patterns(&stale_ctx(Phase::Implement, 15));
    assert!(
        stale
            .iter()
            .any(|d| matches!(d.pattern, WorkflowPattern::StalePhase { .. })),
        "should detect StalePhase when phase is >14 days old"
    );
    let fresh = detect_patterns(&stale_ctx(Phase::Implement, 13));
    assert!(
        !fresh
            .iter()
            .any(|d| matches!(d.pattern, WorkflowPattern::StalePhase { .. })),
        "should not detect StalePhase when phase is <14 days old"
    );
    let archived = detect_patterns(&stale_ctx(Phase::Archive, 30));
    assert!(
        !archived
            .iter()
            .any(|d| matches!(d.pattern, WorkflowPattern::StalePhase { .. })),
        "should not detect StalePhase for archive phase"
    );
}

#[test]
fn looks_complete_detected_in_review_with_handoff() {
    let ctx = ProjectContext {
        name: "test".to_string(),
        phase: Phase::Review,
        phase_started: Utc::now(),
        research_count: 3,
        plan_count: 1,
        design_count: 1,
        handoff_count: 1,
    };
    let detections = detect_patterns(&ctx);
    assert!(
        detections
            .iter()
            .any(|d| d.pattern == WorkflowPattern::LooksComplete),
        "should detect LooksComplete in review phase with handoff"
    );
    // no handoff → no LooksComplete
    let mut no_handoff = ctx;
    no_handoff.handoff_count = 0;
    assert!(
        !detect_patterns(&no_handoff)
            .iter()
            .any(|d| d.pattern == WorkflowPattern::LooksComplete),
        "should not detect LooksComplete without handoff"
    );
    // handoff outside review → no LooksComplete
    let mut outside = no_handoff;
    outside.phase = Phase::Implement;
    outside.handoff_count = 2;
    assert!(
        !detect_patterns(&outside)
            .iter()
            .any(|d| d.pattern == WorkflowPattern::LooksComplete),
        "should not detect LooksComplete outside review phase"
    );
}

#[test]
fn stale_phase_suggestions_include_archive_and_advance() {
    let ctx = stale_ctx(Phase::Research, 20);
    let detections = detect_patterns(&ctx);
    let d = detections
        .iter()
        .find(|d| matches!(d.pattern, WorkflowPattern::StalePhase { .. }))
        .unwrap_or_else(|| panic!("StalePhase should be present"));
    assert!(
        d.suggestions
            .iter()
            .any(|s| s.command.contains("phase next")),
        "StalePhase suggestions should include 'wai phase next'"
    );
    assert!(
        d.suggestions.iter().any(|s| s.command.contains("move")),
        "StalePhase suggestions should include 'wai move'"
    );
}

#[test]
fn looks_complete_suggestions_include_archive_and_advance() {
    let ctx = ProjectContext {
        name: "proj".to_string(),
        phase: Phase::Review,
        phase_started: Utc::now(),
        research_count: 2,
        plan_count: 1,
        design_count: 1,
        handoff_count: 1,
    };
    let detections = detect_patterns(&ctx);
    let d = detections
        .iter()
        .find(|d| d.pattern == WorkflowPattern::LooksComplete)
        .unwrap_or_else(|| panic!("LooksComplete should be present"));
    assert!(
        d.suggestions.iter().any(|s| s.command.contains("move")),
        "LooksComplete suggestions should include 'wai move'"
    );
    assert!(
        d.suggestions
            .iter()
            .any(|s| s.command.contains("phase next")),
        "LooksComplete suggestions should include 'wai phase next'"
    );
}
