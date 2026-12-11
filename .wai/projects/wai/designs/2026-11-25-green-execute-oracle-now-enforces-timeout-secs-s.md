---
tags: [pipeline-run:tdd-ro5-2026-11-25-sunset-mcw-enforce-oracle-timeouts-and-approval-first-gate-order, pipeline-step:green]
---

GREEN: execute_oracle now enforces timeout_secs: spawned child drained via stdout/stderr reader threads (prevents pipe-buffer deadlock during polling), try_wait polled at 100ms, on deadline kill+reap then Err "Oracle '<cmd>' timed out after Ns (killed)"; timeout_secs=0 stays unbounded. Verified: execute_oracle_enforces_timeout passes (~1s, was 5s Ok(None)); narrow suite 22/22; module suite cargo test --bin wai pipeline:: 82/82. Approval-first ordering (evaluate_gates Tier4=Approval before Tier5=Oracles) locked by approval_gate_blocks_oracle_execution.
