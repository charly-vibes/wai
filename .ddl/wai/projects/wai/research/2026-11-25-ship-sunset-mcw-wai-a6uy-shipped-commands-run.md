---
tags: [pipeline-run:tdd-ro5-2026-11-25-sunset-mcw-enforce-oracle-timeouts-and-approval-first-gate-order, pipeline-step:ship-close]
---

SHIP: sunset-mcw / wai-a6uy shipped. commands run: command=git log --oneline -3 → 9936d42 fix(pipeline): enforce oracle timeouts; evaluate approval before oracles + f1a3181 beads: export — wai-a6uy closed (both on main, hooks green incl. ddl-pretender-gate after run_oracle trim to 60 lines and rustfmt). Beads: wai-a6uy CLOSED; wai-wicn filed for process-group kill follow-up; openspec change fix-gate-approval-first-and-oracle-timeout committed (strict-valid). Diff inspected: gates.rs restructure (push_oracle_failure, spawn_oracle, drain_oracle_pipes, poll_oracle_exit, oracle_outcome) + tests (scaffold + 3 oracle outcome tests). Next: human runs 'wai pipeline approve' then 'wai pipeline next' completes the run; sunset side: install rebuilt binary + close sunset-mcw + push.
