---
tags: [pipeline-run:tdd-ro5-2026-11-25-sunset-mcw-enforce-oracle-timeouts-and-approval-first-gate-order, pipeline-step:orient]
---

ORIENT: sunset-mcw diagnoses two pipeline defects: (1) execute_oracle ignores the TOML timeout (plain wait_with_output, gates.rs) so slow oracles hang until the caller wrapper kills wai (exit 124 at 90s); (2) evaluate_gates runs Tier-4 oracles before the Tier-5 approval check, burning minutes of oracle wall-time on unapproved ship-close. Fix: enforce timeout via try_wait poll + kill, and move approval before oracles. Task = wai-a6uy (cross-ref sunset-mcw). Tests exist in tests_gates.rs/tests_coverage_oracle.rs; narrow gate: cargo test --lib pipeline::
