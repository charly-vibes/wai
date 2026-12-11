---
tags: [pipeline-run:tdd-ro5-2026-11-21-doctor-check-tdd-ro5-gate-rule-presence, pipeline-step:refactor]
---

REFACTOR: hoisted duplicate inner `use crate::config::pipelines_dir` to module top (single import); no behavior change.

Verified:
- `cargo test tdd_ro5_gate` — 4 passed; 0 failed (5.2s)
- `cargo test` (full suite) — 160 lib + 539 bin + all integration targets passed; 0 failed (66s)

Appended: extracted run_tie_with_warning() from cmd_spawn (function_lines 67>60 under pretender 0.13.0); tie comment at call site corrected. Verified: command=`cargo test --bin wai "pipeline::"` → 95 passed 0 failed; command=`pretender check --mode gate` → 0 new; refactor-step tester lane subagent:wai-ygn2:test-refactor-retry3 → exit 0, 95 passed 0 failed.
