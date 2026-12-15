---
tags: [pipeline-run:tdd-ro5-2026-11-21-doctor-check-tdd-ro5-gate-rule-presence, pipeline-step:plan]
---

PLAN: doctor check tdd-ro5-gate — warn when .wai/resources/pipelines/tdd-ro5.toml exists but .omp/rules/tdd-ro5-gate.md missing; fix_fn writes embedded template src/templates/tdd-ro5-gate.md; fail-open, silent when green or not opted-in. Out of scope: repos without tdd-ro5.toml, user-level omp rules, other agent tools. Tests: 4 (warn/pass/silent/fix-writes-file). Narrow: cargo test --lib doctor::checks_pipeline; full: cargo test
