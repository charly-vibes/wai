---
tags: [pipeline-run:tdd-ro5-2026-12-01-wai-2how-review-follow-ups-step-stamp-gate-clarity, pipeline-step:plan]
---

wai-ygn2 — desired behavior: a --lane test checkpoint tied to the run but missing step_id produces a gate failure that names the step-stamp gap (not a bare 'no distinct tester'); cmd_spawn warns on stdout when run_id stamps but step_id cannot; alias import removed; comment accurate. Out of scope: EDGE-002 completion tie-in (filed as wai-vupw). Tests: red = distinct_tester_gate_hints_at_missing_step_stamp (test checkpoint, run-tied, step_id None → failure contains 'step stamp'); existing 6 evaluator tests must stay green. Narrow command: cargo test --bin wai 'pipeline::'. Full: just test. Files: gates_distinct_tester.rs (no-tester message branch), orchestration/spawn.rs (warning + comment), gates.rs (import rename), tests_gates.rs (new test).
