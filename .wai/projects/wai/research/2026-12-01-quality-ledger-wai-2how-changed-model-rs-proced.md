---
tags: [pipeline-run:tdd-ro5-2026-12-01-wai-2how-editor-tester-procedural-gate-on-green-refactor-steps, pipeline-step:quality-ledger]
---

QUALITY LEDGER wai-2how:
Changed: model.rs (ProceduralGate require_distinct_tester + Default derive + predicate method), pipeline_spawn.rs (SpawnCheckpoint lane/run_id/step_id serde-defaulted), gates.rs (distinct_tester_failures evaluator in procedural tier, wai_dir-based spawns path, summary/print rendering, gate-status condition), orchestration/spawn.rs (cmd_spawn --lane + active_run_tie auto-stamp, spawn-resume inherits tie, spawns_dir_at helper), mod.rs + cli/subcommands.rs (--lane flag), templates/tdd-ro5.toml (knob on green+refactor, prompts route test passes through spawn --lane test), tests_gates.rs + tests_coverage_oracle.rs (9 new tests), tests/fixtures/pipeline-rendered-baseline-vsn6/tdd-ro5.txt (regenerated).
Verified: command='cargo test --bin wai pipeline::' → 91 passed 0 failed; dogfood: refactor-step gate passed with a real spawned tester lane (subagent:wai-2how:test-refactor, lane=test, run-tied checkpoint verified stamped run_id+step_id).
Review: RO5U pass, 0 critical, 0 high, 0 medium (2 fixed in-review), 3 low tracked.
Risks: evaluator silently skips corrupt checkpoints (defensive); gate verifies spawn EXISTENCE + brief isolation, not tester completion — orchestrator must probe spawn-status before advancing (prompt instructs this); legacy lane-less spawns tied to a run block its gate (intentional, message guides re-spawn).
Next: commit wai-2how; re-install wai binary (cargo install --path .) so the CLI on PATH has --lane.
