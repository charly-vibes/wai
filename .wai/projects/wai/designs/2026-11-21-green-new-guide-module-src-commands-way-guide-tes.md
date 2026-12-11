---
tags: [pipeline-run:tdd-ro5-2026-11-21-way-testing-guide-hegel-pbt-bombadil-ui-pbt-kani, pipeline-step:green]
---

GREEN: new guide module src/commands/way/guide/testing.rs (facilitation guide + 2 unit tests), wired into guide/mod.rs + AVAILABLE_TOPICS + match arm in way/mod.rs.

VERIFIED (commands run, all exit 0):
- `cargo test --test way_test` → 8 passed; 0 failed (both RED tests now green + 2 unit tests)
- `just test` (testaruda exec loop) → exit_code 0, ingested
- `cargo clippy --all-targets -- -D warnings` → finished, no new warnings (1 pre-existing manifest lint, untouched files)
- `cargo fmt --check` → clean
