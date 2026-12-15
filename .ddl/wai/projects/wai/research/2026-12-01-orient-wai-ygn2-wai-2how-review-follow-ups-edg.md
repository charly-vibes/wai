---
tags: [pipeline-run:tdd-ro5-2026-12-01-wai-2how-review-follow-ups-step-stamp-gate-clarity, pipeline-step:orient]
---

ORIENT: wai-ygn2 — wai-2how review follow-ups (EDGE-001/CLAR-001/CLAR-002 from RO5U review of 1c58819). Task: distinct-tester gate must name the step-stamp gap when a lane=test run-tied checkpoint carries step_id=None; spawn prints a warning when run ties but step stamp fails; vestigial alias import removed; active_run_tie comment corrected. Base: d91457f. Files: src/commands/pipeline/gates_distinct_tester.rs, src/commands/pipeline/gates.rs (import), src/commands/pipeline/orchestration/spawn.rs, tests_gates.rs.
