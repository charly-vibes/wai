---
tags: [pipeline-run:tdd-ro5-2026-11-25-sunset-mcw-enforce-oracle-timeouts-and-approval-first-gate-order, pipeline-step:red]
---

RED: command=cargo test --bin wai pipeline::tests_coverage_oracle expected failure=execute_oracle_enforces_timeout -> FAILED 'expected timeout error, got Ok(None)' after 5.00s (timeout param ignored, plain wait_with_output). approval_gate_blocks_oracle_execution already passes: its production fix (approval tier moved before oracles in evaluate_gates) was staged before the test was written; test retained as regression lock on the new ordering. Remaining GREEN work: implement kill-on-deadline in execute_oracle.
