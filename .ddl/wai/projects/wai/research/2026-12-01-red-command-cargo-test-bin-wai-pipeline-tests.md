---
tags: [pipeline-run:tdd-ro5-2026-12-01-wai-2how-editor-tester-procedural-gate-on-green-refactor-steps, pipeline-step:red]
---

RED: command='cargo test --bin wai pipeline::tests_gates'; expected failure=7 compile errors — E0560 ProceduralGate has no field require_distinct_tester (tests_gates.rs:815 + tests_coverage_oracle.rs), E0432/E0609 SpawnCheckpoint missing lane/run_id/step_id fields — exactly the missing behavior under test, not setup breakage. Tests added: distinct_tester_gate_fails_without_test_checkpoint, distinct_tester_gate_passes_with_distinct_tester, distinct_tester_gate_fails_on_shared_session, distinct_tester_gate_fails_on_contaminated_brief, distinct_tester_gate_fails_on_legacy_checkpoint_without_lane, distinct_tester_gate_ignores_checkpoints_from_other_runs_or_steps, format_gate_summary_renders_distinct_tester, builtin_template_tdd_ro5_requires_distinct_tester, procedural_gate_toml_parses_distinct_tester.
