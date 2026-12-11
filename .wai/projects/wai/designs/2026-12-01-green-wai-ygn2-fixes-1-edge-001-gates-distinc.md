---
tags: [pipeline-run:tdd-ro5-2026-12-01-wai-2how-review-follow-ups-step-stamp-gate-clarity, pipeline-step:green]
---

GREEN: wai-ygn2 fixes. (1) EDGE-001: gates_distinct_tester.rs no_tester_failure() — when a lane=test run-tied checkpoint carries step_id=None the failure names the step-stamp gap ('a --lane test checkpoint exists but carries no step stamp … re-spawn the tester while this step is current') instead of the bare 'no distinct tester'; orchestration/spawn.rs cmd_spawn prints a warning when run_id stamps but step_id fails; active_run_tie doc corrected (CLAR-002: run-tied/step-untied, not 'untied'). (2) CLAR-001: gates.rs imports distinct_tester_failures under its real name, alias removed. Verified: command='cargo test --bin wai "pipeline::"' → 95 passed 0 failed (new red→green test distinct_tester_gate_hints_at_missing_step_stamp); cargo clippy --all-targets → 0 errors; cargo fmt clean.
