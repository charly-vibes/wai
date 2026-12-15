---
tags: [pipeline-run:tdd-ro5-2026-12-03-bundle-tests-pass-sh-oracle-for-tdd-ro5-template-gh-35-wai-0g2v, pipeline-step:orient]
---

ORIENT: tdd-ro5 template declares four tests-pass oracle gates (tdd-ro5.toml:114/157/207/266) but bundled_oracles_for (src/commands/pipeline/setup.rs) ships only release-docs-fresh.sh for tdd-ro5; fresh init dies at first gate with resolve_oracle_command 'Oracle tests-pass not found' (gates.rs:559-571). Fix: bundle tests-pass.sh in the tdd-ro5 arm, mirroring epic-orchestrator. Failing test added first in tests/suite_pipeline_init_tdd_ro5_ships_release_oracle_script.rs.
