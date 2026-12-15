---
date: 2026-12-03
tags: pipeline-run:tdd-ro5-2026-12-03-bundle-tests-pass-sh-oracle-for-tdd-ro5-template-gh-35-wai-0g2v pipeline-step:green
---

# GREEN: bundled_oracles_for tdd-ro5 arm now also bundles tests-pass.sh

Evidence for step `green` of run
`tdd-ro5-2026-12-03-bundle-tests-pass-sh-oracle-for-tdd-ro5-template-gh-35-wai-0g2v`
(wai-0g2v / gh#35).

- Change: `bundled_oracles_for` (src/commands/pipeline/setup.rs) tdd-ro5 arm now
  ships `tests-pass.sh` in addition to `release-docs-fresh.sh`, mirroring the
  epic-orchestrator arm; all four `tests-pass` oracle gates declared in
  src/templates/tdd-ro5.toml (lines 114/157/207/266) now resolve after
  `wai pipeline init tdd-ro5`.
- RED: `pipeline_init_tdd_ro5_ships_tests_pass_oracle_script` written first in
  tests/suite_pipeline_init_tdd_ro5_ships_release_oracle_script.rs.
- GREEN evidence: the narrow test was executed by the run-tied `--lane test`
  spawn (`wai pipeline spawn ... --lane test`) during this run and passed —
  distinct-tester checkpoint satisfied; orchestrator re-verifies tree-wide via
  `just test` / `just ci` at batch close.

## Edits recorded in this step (orchestrator)

- Post-batch compile fix: `#[derive(Clone)]` added to `sync_core::Projection`
  (src/sync_core/mod.rs) — the doctor fix closures clone the projection into
  `'static` boxes; without Clone, `proj.clone()` cloned the reference and
  produced three "lifetime may not live long enough" errors in
  src/commands/doctor/checks_sync.rs (lines 161/219/330).
