# Tasks: add-feature-ship-gate

Implementing ticket: **wai-vqd8.12** (consumes this design; its own per-ticket
oracle work ships in the same slice). Sequencing: the e2e-failure filing
handoff requires the wai-vqd8.25 fingerprint filing path (or lands with it).

## 1. Regression tests (red-first)

- [ ] 1.1 `feature_ship_template_declares_feature_oracles` (scenario: Gate
      passes and the ship proceeds): template scan asserts
      `src/templates/feature-ship.toml` declares explicit-command oracle gates
      `ah check` (frozen core) and `just e2e`, a completeness gate step, a
      manual-scenario approval step, and an archive step
      (`openspec archive --yes`) as the final step
- [ ] 1.2 `failing_feature_oracle_blocks_and_is_named` (scenario: Failing
      feature oracle blocks the ship and is named): gate test — stubbed oracle
      exiting nonzero blocks advancement with a failure message naming the
      oracle; the change directory is not archived
- [ ] 1.3 `e2e_failure_filed_via_fingerprint_path` (scenario: e2e failure is
      filed as a found_by e2e bug): with the flag on and a stubbed `just`,
      e2e failure creates a bd ticket (stub) carrying `found_by: e2e` and the
      repo+kind+location fingerprint; a second identical failure appends a
      note to the existing open ticket instead of creating a duplicate
- [ ] 1.4 `tdd_ro5_ship_close_has_no_feature_oracles` (scenario: Per-ticket
      ship-close never runs feature oracles): template scan asserts the
      tdd-ro5 ship-close gate declares only per-ticket oracles (tests-pass,
      release-docs-fresh, level/metrics/falsifier oracles per wai-vqd8.12) and
      no `ah` / `just e2e` command anywhere in tdd-ro5.toml
- [ ] 1.5 `feature_ship_blocks_on_open_tasks` (scenario: Run with open tasks
      is blocked at the completeness gate): a change with an unchecked task or
      an open referencing bd ticket blocks past the completeness gate naming
      the open item, and no oracle runs
- [ ] 1.6 `flag_off_leaves_todays_behaviour` (scenario: Flag off leaves
      today's behaviour): with the flag off, no feature-ship gating behaviour
      is reachable; tdd-ro5 ship-close keeps the current approval flow

## 2. Implementation

- [ ] 2.1 `src/templates/feature-ship.toml`: steps `complete` →
      `frozen-core-check` → `e2e` → `manual-scenarios` (approval-gated, always)
      → `ship` (records evidence; archive runs after gates pass); oracle
      timeouts per design (ah check ~300s, e2e ~1800s budget)
- [ ] 2.2 `src/commands/pipeline/gates.rs`: oracle-failure → filing handoff —
      e2e oracle failure output handed to the shared wai-vqd8.25 filing
      helper behind the flag (one filing path for escalations and e2e)
- [ ] 2.3 Pipeline registration and surfaces that name pipelines
      (`src/help.rs`, `src/commands/pipeline/setup.rs`, doctor pipeline
      checks); CLAUDE.md pipelines table refreshed via `wai init` — never
      hand-edited (managed block)

## 3. Validation

- [ ] 3.1 `just test` green (1.1–1.6 included)
- [ ] 3.2 `openspec validate add-feature-ship-gate --strict`
- [ ] 3.3 Live validation: run `feature-ship` on a completed toy change with
      stubbed oracles — pass ships (archives), injected e2e failure blocks,
      names the oracle, and files `found_by: e2e`
