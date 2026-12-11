//! Purpose: gate display helpers for the pipeline gate tiers.
//! Responsibilities: the one-line gate summary, the full gate-status print
//! (structural/procedural/verify/coverage/oracle/approval tiers), and the
//! per-tier printers.
//! Rationale: split out of `gates.rs` to keep each file within the repo's
//! 1000-line file limit and the 60-line function limit.

use owo_colors::OwoColorize;

use std::path::Path;

use super::gates::{ArtifactInfo, find_step_artifacts};
use crate::commands::pipeline::{
    ApprovalGate, OracleGate, PipelineDefinition, PipelineRun, PipelineStep, ProceduralGate,
    StepGate, StructuralGate, VerifyGate,
};
use miette::Result;

// ─── Display helpers ──────────────────────────────────────────────────────────

/// Format a one-line gate summary for a step.
pub(super) fn format_gate_summary(gate: &Option<StepGate>) -> String {
    let Some(g) = gate else {
        return String::new();
    };
    let mut parts = Vec::new();
    if g.structural.is_some() {
        parts.push("structural");
    }
    if let Some(p) = &g.procedural {
        parts.push("procedural");
        if p.requires_distinct_tester() {
            parts.push("distinct-tester");
        }
        if p.require_spawned_lane.is_some() {
            parts.push("spawned-lane");
        }
        if p.require_batch_review {
            parts.push("batch-review");
        }
    }
    if let Some(v) = &g.verify {
        if v.skip_ledger {
            parts.push("skip-ledger");
        }
        if v.require_second_reviewer {
            parts.push("second-reviewer");
        }
        if v.canary_check {
            parts.push("canary");
        }
    }
    if g.coverage.is_some() {
        parts.push("coverage");
    }
    if !g.oracles.is_empty() {
        parts.push("oracle");
    }
    if g.approval.is_some() {
        parts.push("approval");
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("[{}]", parts.join(" + "))
    }
}

/// Print gate status for a single step.
pub(super) fn print_gate_status(
    step: &PipelineStep,
    run: Option<&PipelineRun>,
    _definition: Option<&PipelineDefinition>,
    project_root: &Path,
) -> Result<()> {
    println!();
    println!("  {} Step: {}", "◆".cyan(), step.id.bold());

    let Some(ref gate) = step.gate else {
        println!(
            "    {} No gates configured for step '{}'.",
            "•".dimmed(),
            step.id
        );
        println!();
        return Ok(());
    };

    let live = run.is_some();
    let step_artifacts = if live {
        let r = run.unwrap();
        find_step_artifacts(project_root, &r.run_id, &step.id)
    } else {
        Vec::new()
    };

    if let Some(ref sg) = gate.structural {
        print_structural_gate(sg, live, &step_artifacts);
    }
    if let Some(pg) = &gate.procedural
        && (pg.require_review || pg.requires_distinct_tester())
    {
        print_procedural_gate(pg, live, &step_artifacts);
    }
    print_verify_gate(gate.verify.as_ref());
    if let Some(ref cg) = gate.coverage
        && cg.require_input_manifest
    {
        println!("    {} Coverage: require input manifest", "•".dimmed(),);
    }
    print_oracle_gates(&gate.oracles);
    if let Some(ref ag) = gate.approval
        && ag.required
    {
        print_approval_gate(ag, run, &step.id);
    }

    println!();
    Ok(())
}

/// ✓ when live and satisfied, ✗ when live and unsatisfied, • when dry.
fn pass_icon(passed: bool, live: bool) -> String {
    match (live, passed) {
        (true, true) => "✓".green().to_string(),
        (true, false) => "✗".red().to_string(),
        (false, _) => "•".dimmed().to_string(),
    }
}

fn print_structural_gate(sg: &StructuralGate, live: bool, step_artifacts: &[ArtifactInfo]) {
    let type_desc = if sg.types.is_empty() {
        "any".to_string()
    } else {
        sg.types.join("/")
    };
    let matching: Vec<_> = if sg.types.is_empty() {
        step_artifacts.to_vec()
    } else {
        step_artifacts
            .iter()
            .filter(|a| sg.types.contains(&a.artifact_type))
            .cloned()
            .collect()
    };
    let icon = pass_icon(matching.len() >= sg.min_artifacts, live);
    let found = if live {
        format!(" — found {}", matching.len())
    } else {
        String::new()
    };
    println!(
        "    {} Structural: min {} {} artifact(s){}",
        icon, sg.min_artifacts, type_desc, found
    );
}

fn print_procedural_gate(pg: &ProceduralGate, live: bool, step_artifacts: &[ArtifactInfo]) {
    let type_desc = if pg.review_types.is_empty() {
        "all (except review)".to_string()
    } else {
        pg.review_types.join("/")
    };
    if live && pg.require_review {
        let reviews: Vec<_> = step_artifacts
            .iter()
            .filter(|a| a.artifact_type == "review")
            .collect();
        let missing: Vec<_> = step_artifacts
            .iter()
            .filter(|a| {
                if a.artifact_type == "review" {
                    return false;
                }
                if !pg.review_types.is_empty() && !pg.review_types.contains(&a.artifact_type) {
                    return false;
                }
                !reviews
                    .iter()
                    .any(|r| r.reviews_target.as_deref() == Some(&a.filename))
            })
            .collect();
        let icon = pass_icon(missing.is_empty(), live);
        println!(
            "    {} Procedural: require review for {} types — {} unreviewed",
            icon,
            type_desc,
            missing.len()
        );
    } else if pg.require_review {
        println!(
            "    {} Procedural: require review for {} types",
            "•".dimmed(),
            type_desc
        );
    }
    if let Some(mc) = pg.max_critical {
        println!("      {} max_critical: {}", "•".dimmed(), mc);
    }
    if let Some(mh) = pg.max_high {
        println!("      {} max_high: {}", "•".dimmed(), mh);
    }
    if pg.requires_distinct_tester() {
        println!(
            "      {} require_distinct_tester: true (editor≠tester, wai-2how)",
            "•".dimmed()
        );
    }
}

fn print_verify_gate(vg: Option<&VerifyGate>) {
    let Some(vg) = vg else { return };
    if vg.require_second_reviewer {
        println!(
            "      {} require_second_reviewer: true (wai-vqd8.5)",
            "•".dimmed()
        );
    }
    if vg.canary_check {
        println!("      {} canary_check: true (wai-vqd8.6)", "•".dimmed());
    }
    if vg.skip_ledger {
        println!("      {} skip_ledger: true (wai-vqd8.24)", "•".dimmed());
    }
}

fn print_oracle_gates(oracles: &[OracleGate]) {
    for oracle in oracles {
        let scope = oracle.scope.as_deref().unwrap_or("artifact");
        let desc = oracle.description.as_deref().unwrap_or("");
        if !desc.is_empty() {
            println!(
                "    {} Oracle: {} — {} (scope: {})",
                "•".dimmed(),
                oracle.name,
                desc,
                scope
            );
        } else {
            println!(
                "    {} Oracle: {} (scope: {})",
                "•".dimmed(),
                oracle.name,
                scope
            );
        }
    }
}

fn print_approval_gate(ag: &ApprovalGate, run: Option<&PipelineRun>, step_id: &str) {
    let msg = ag.message.as_deref().unwrap_or("required");
    if let Some(r) = run {
        let icon = pass_icon(r.approvals.contains_key(step_id), true);
        let state = if r.approvals.contains_key(step_id) {
            "approved"
        } else {
            "pending"
        };
        println!("    {} Approval: {} ({})", icon, msg, state);
    } else {
        println!("    {} Approval: {}", "•".dimmed(), msg);
    }
}
