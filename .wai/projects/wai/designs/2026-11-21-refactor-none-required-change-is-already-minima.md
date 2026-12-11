---
tags: [pipeline-run:tdd-ro5-2026-11-21-way-testing-guide-hegel-pbt-bombadil-ui-pbt-kani, pipeline-step:refactor]
---

REFACTOR: none required — change is already minimal (one new guide module following the existing guide pattern; wiring matches neighboring topics 1:1). No behavior expansion, no cleanup.

VERIFIED: `cargo test --test way_test` re-run post-step → 8 passed; 0 failed (exit 0).
