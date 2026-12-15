---
tags: [pipeline-run:tdd-ro5-2026-12-03-bundle-tests-pass-sh-oracle-for-tdd-ro5-template-gh-35-wai-0g2v, pipeline-step:red]
---

RED: command=cargo test --test suite_pipeline_init_tdd_ro5_ships_release_oracle_script pipeline_init_tdd_ro5_ships_tests_pass (run deferred to orchestrator per ticket contract). Expected failure: fs::metadata .wai/resources/oracles/tests-pass.sh errors 'No such file' because bundled_oracles_for tdd-ro5 arm omits it.
