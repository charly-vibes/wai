---
tags: [pipeline-run:tdd-ro5-2026-11-21-way-testing-guide-hegel-pbt-bombadil-ui-pbt-kani, pipeline-step:fix-review]
---

RO5U-FIXES: fixed=markdown links flattened to plain names+URLs in guide/testing.rs (finding 1); none required for finding 2 (accepted heuristic, advisory-only surface) and finding 3 (no findings).

verified: commands run —
- command=`cargo test --bin wai testing` → 2 passed; 0 failed
- command=`cargo test --test way_test` → 8 passed; 0 failed
- command=`cargo fmt --check` → clean
- command=`cargo clippy --all-targets -- -D warnings` → clean (1 pre-existing manifest lint, untouched files)
