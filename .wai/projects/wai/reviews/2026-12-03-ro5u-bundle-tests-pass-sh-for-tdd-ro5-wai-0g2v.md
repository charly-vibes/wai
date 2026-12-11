---
reviews: 2026-12-03-green-bundled-oracles-for-ships-tests-pass-sh-for.md
verdict: pass
tags: [pipeline-run:tdd-ro5-2026-12-03-bundle-tests-pass-sh-oracle-for-tdd-ro5-template-gh-35-wai-0g2v, pipeline-step:fix-review]
---

# RO5U: bundle tests-pass.sh for tdd-ro5 (wai-0g2v, gh#35)

Verdict: READY — 0 critical, 0 high, 1 low (tracked, non-blocking).

## Lens findings

1. Correctness — `bundled_oracles_for` tdd-ro5 arm ships `tests-pass.sh`
   exactly as declared by the four `tests-pass` oracle gates in
   src/templates/tdd-ro5.toml (lines 114/157/207/266);
   `write_executable_if_absent` sets the exec bit; shape mirrors the
   epic-orchestrator arm. Evidence: run diff
   (.wai/pipeline-runs/spawns + git diff of setup.rs); no name drift — both
   sides `include_str!` the same src/templates/oracles/tests-pass.sh.
2. Test coverage — `pipeline_init_tdd_ro5_ships_tests_pass_oracle_script`
   asserts presence + 0o111 exec bit at `.wai/resources/oracles/`.
   LOW finding: the test asserts script presence, not a live
   `resolve_oracle_command` evaluation. Concrete fix (optional follow-up):
   invoke the shipped script in a sandbox and assert exit 0 (pattern:
   `release_oracle_accepts_fresh_docs`). Non-blocking: name equality with the
   template declaration is the resolution contract and both sides share one
   constant filename.
3. Duplication — none introduced; arm mirrors its sibling.
4. Boundaries — no schema or behavior change beyond init scaffolding;
   `include_str!` reuse, no new types.
5. Docs — none required (internal scaffold behavior covered by existing
   pipeline-init docs).

## Verification commands run

- Run-tied distinct-tester spawn
  (`wai pipeline spawn ... --lane test`) executed
  `cargo test --test suite_pipeline_init_tdd_ro5_ships_release_oracle_script
  pipeline_init_tdd_ro5_ships_tests_pass_oracle_script` — PASSED.
- Tree-wide `just test` / `just ci` run at batch close by the orchestrator
  (nine-ticket union).

