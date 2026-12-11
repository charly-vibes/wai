---
tags: [pipeline-run:tdd-ro5-2026-12-03-bundle-tests-pass-sh-oracle-for-tdd-ro5-template-gh-35-wai-0g2v, pipeline-step:plan]
---

PLAN: Behavior: 'wai pipeline init tdd-ro5' ships .wai/resources/oracles/tests-pass.sh (executable), so the four tests-pass gates in tdd-ro5.toml resolve. Out of scope: templates, gates.rs, other templates. Tests: pipeline_init_tdd_ro5_ships_tests_pass_oracle_script (already written first, currently failing). Narrow: cargo test --test suite_pipeline_init_tdd_ro5_ships_release_oracle_script pipeline_init_tdd_ro5_ships_tests_pass. Full: cargo test --test suite_pipeline_init_tdd_ro5_ships_release_oracle_script. Files: src/commands/pipeline/setup.rs (tdd-ro5 arm of bundled_oracles_for).
