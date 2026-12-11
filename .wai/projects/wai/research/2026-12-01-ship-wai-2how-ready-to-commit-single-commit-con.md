---
tags: [pipeline-run:tdd-ro5-2026-12-01-wai-2how-editor-tester-procedural-gate-on-green-refactor-steps, pipeline-step:ship-close]
---

SHIP: wai-2how ready to commit — single commit containing the gate implementation, tests, template, baseline fixture. bd issue stays open until commit lands (ship-close commits atomically; issue closes with commit reference). Ticket scope fully implemented: require_distinct_tester knob on green+refactor, template-parse tests present/absent/firing, wai pipeline gates renders the knob, module tests green.

Verified: command=`just test` (testaruda affected set) → 54 hold-outs, 0 actual failures, CALIBRATED; command=`cargo test --bin wai "pipeline::"` → 94 passed 0 failed; pre-commit gates green on both commits; cargo clippy --all-targets → 0 errors.
