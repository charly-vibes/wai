---
tags: [pipeline-run:tdd-ro5-2026-11-25-sunset-mcw-enforce-oracle-timeouts-and-approval-first-gate-order, pipeline-step:fix-review]
---

RO5U-FIXES: critical=0 high=0. MEDIUM CORR-001 (grandchildren survive timeout kill) deferred with reason, tracked as wai-wicn (process-group kill needs libc/nix pre_exec surface beyond minimal fix; new behavior strictly better than prior no-kill). LOW CORR-003 FIXED cheap: try_wait error arm now kill+reaps child and both drain threads join at a single site before surfacing the wait error (no detached readers). LOW CORR-002 accepted (deadline poll-window race, bounded by 100ms granularity). LOW EDGE-001 accepted (timeout surfaces as clean Error exit, not gate line). commands run: command=cargo test --bin wai pipeline:: → 82 passed 0 failed; command=cargo clippy --bin wai → clean.
