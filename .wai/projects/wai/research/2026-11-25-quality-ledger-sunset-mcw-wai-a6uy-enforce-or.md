---
tags: [pipeline-run:tdd-ro5-2026-11-25-sunset-mcw-enforce-oracle-timeouts-and-approval-first-gate-order, pipeline-step:quality-ledger]
---

QUALITY LEDGER: sunset-mcw / wai-a6uy — enforce oracle gate timeouts + approval-first gate order.

Changed:
- src/commands/pipeline/gates.rs: evaluate_gates Tier 4 is now Approval (fail-fast before expensive oracles; Tier 5 Oracles); execute_oracle enforces timeout_secs via pipe-drain reader threads + 100ms try_wait poll + kill/reap at deadline (Err 'Oracle <cmd> timed out after Ns (killed)'); try_wait error arm cleans up child and drain threads. timeout_secs=0 stays unbounded; default 30s now actually enforced.
- src/commands/pipeline/tests_coverage_oracle.rs: + execute_oracle_enforces_timeout (sleep 5 @ timeout 1 → Err <4s), + approval_gate_blocks_oracle_execution (approval failure without running the touch oracle; mtime unchanged).

Verified:
commands run: command=cargo test --bin wai pipeline::tests_coverage_oracle → 22 passed 0 failed (RED pre-fix: timeout test FAILED 'got Ok(None)' after 5.00s); command=cargo test --bin wai pipeline:: → 82 passed 0 failed; command=cargo clippy --bin wai → clean; live run proof: unapproved refactor advance failed the tests-pass oracle fast and, with approval unmet, ship-close will fail fast on approval instead of running 300s+600s of oracles.

Review:
- RO5U READY (reviews/2026-11-25-ro5u-sunset-mcw-oracle-timeout-approval-first.md): critical 0, high 0, medium 1 deferred→wai-wicn (process-group kill), low 3 (1 fixed CORR-003, 2 accepted).

Risks:
- timed-out oracle aborts 'wai pipeline next' with Error and non-zero exit (by design; replaces indefinite hang); grandchildren of a killed oracle may outlive it (tracked wai-wicn).

Next:
- ship-close: inspect diff, close wai-a6uy, commit atomically, record SHIP, then human runs 'wai pipeline approve' to complete the run.
