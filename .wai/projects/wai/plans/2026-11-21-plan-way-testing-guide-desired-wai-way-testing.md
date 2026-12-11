---
tags: [pipeline-run:tdd-ro5-2026-11-21-way-testing-guide-hegel-pbt-bombadil-ui-pbt-kani, pipeline-step:plan]
---

PLAN way-testing-guide: DESIRED: 'wai way testing' prints a facilitation guide recommending the PBT/formal stack — Hegel (hegel.dev, hegeltest crate) for Rust PBT, Bombadil (antithesishq/bombadil) for web+terminal UI PBT, Kani (model-checking.github.io/kani) for Rust model checking; testaruda as exec harness. OUT OF SCOPE: way checks (no new check), docs/commands.md, doctor, product behavior. TESTS (tests/way_test.rs, RED first): (1) 'wai way testing' exits 0, stdout mentions Hegel/Bombadil/Kani + the three URLs; (2) unknown-topic error message lists 'testing' among available topics. NARROW: cargo test --test way_test. FULL: just test-full. FILES: src/commands/way/guide/testing.rs (new), guide/mod.rs, way/mod.rs, tests/way_test.rs.
