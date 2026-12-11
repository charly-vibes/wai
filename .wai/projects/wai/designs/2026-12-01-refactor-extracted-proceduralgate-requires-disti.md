---
tags: [pipeline-run:tdd-ro5-2026-12-01-wai-2how-editor-tester-procedural-gate-on-green-refactor-steps, pipeline-step:refactor]
---

REFACTOR: extracted ProceduralGate::requires_distinct_tester() predicate (4 call sites in gates.rs deduplicated); distinct_tester_failures internal guard removed (caller guards); spawns_dir_at(project_root) avoids double require_project in cmd_spawn. Verified: command='cargo test --bin wai pipeline::' → 91 passed 0 failed. Distinct tester lane spawned for this step: subagent:wai-2how:test-refactor (lane=test, run-tied) — exited green: 'cargo test --bin wai pipeline::' green, diff byte-identical to git diff. Note: binary on PATH (~/.cargo/bin/wai) is stale (f1a3181) — dev builds via ./target/debug/wai used for spawn.
