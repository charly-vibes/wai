---
tags: [pipeline-run:tdd-ro5-2026-11-21-doctor-check-tdd-ro5-gate-rule-presence, pipeline-step:ship-close]
---

QUALITY LEDGER: Changed=src/templates/tdd-ro5-gate.md (new, embedded TTSR rule w/ review fixes: softened opener, truthful test-file note, +.c/.h/.cc/.cpp/.hpp scope), src/commands/doctor/checks_pipeline.rs (TDD_RO5_GATE_RULE const, check_tdd_ro5_gate opt-in detect+warn+fix_fn, hoisted pipelines_dir import), src/commands/doctor/mod.rs (registry entry tdd-ro5-gate, import, 5 unit tests), CHANGELOG.md (Unreleased/Added). Review=RO5U pass, M1 fixed (other-pipeline edge test), max_critical 0.

Verified:
- `cargo test tdd_ro5_gate` — 5 passed; 0 failed (8.0s)
- `cargo test` (full suite) — 160 lib + 539 bin + all integration targets passed; 0 failed (66s)
- `just lint` — clean; 1 pre-existing `indicatif` unused-dependency manifest warning, unrelated to this change
- `cargo run -- doctor --json` — `tdd-ro5-gate` present in live report, green on this repo (rule installed)

Risks=doctor check operates at repo root like check_pipeline_definitions (multi-project workspaces use same root semantics); binary release not cut, installed brew binary still 2026.11.17 without the check. Next=human approval: wai pipeline approve (done), then atomic commit (exactly: CHANGELOG.md, src/commands/doctor/checks_pipeline.rs, src/commands/doctor/mod.rs, src/templates/tdd-ro5-gate.md — exclude the pre-existing .beads/backup/backup_state.json modification). Rollout (RO5U-2 corrected): install/release new binary → `wai doctor --fix` installs the rule in opted-in repos; `wai init` only flags the gap (init.rs:75-77 — "Repair is doctor's channel"), it does not apply fixes.
