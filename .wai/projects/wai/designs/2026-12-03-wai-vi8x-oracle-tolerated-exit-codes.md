---
tags: [pipeline-run:tdd-ro5-2026-12-03-wai-vi8x-oracle-tolerated-exit-codes, pipeline-step:design]
---

DESIGN (wai-vi8x, gh#64 — design lane, NO code): oracle gates must be able to tolerate benign non-zero exit codes instead of hard-failing on them.

## Problem

The gate oracle runner treats ANY non-zero exit as failure: `oracle_outcome` (src/commands/pipeline/gates.rs:653-665) maps `status.success()` false straight to `OracleOutcome::Failed`, regardless of the code. Testaruda's tolerance contract is 0/10/20 green (exit 4 = stale-store retry), so a tests-pass oracle wrapping `testaruda exec` hard-fails gates on 10/20 even though the tests passed.

Separately, zero-applicable-artifacts scope today yields an accidental vacuous pass: `run_oracle` (gates.rs:471-514) returns an empty failure list with no signal that zero checks ran.

## Decision — option (a): `tolerate_exit` on OracleGate

Chosen over the alternatives: add a `tolerate_exit` list to `OracleGate` (src/commands/pipeline/model.rs:80-93), wired through `run_oracle` / `oracle_outcome`.

- **Default when unspecified: empty** — strict, backward-compatible. Existing pipelines behave identically.
- The tdd-ro5 template's tests-pass gates get `tolerate_exit = [10, 20]`.
- **Exit 4 (stale-store retry) is NOT tolerated** — the retry stays the runner's job, not the gate's. The gate only accepts the tolerance contract's green codes.

## Vacuous-pass semantics — made explicit

Scope "artifact" with zero applicable artifacts ⇒ **Passed** plus a visible "0 checks ran" line in gate output. Never silent. Precedent: `wai pipeline wait` `WaitOutcome::ZeroChecks` (src/pipeline_wait.rs). This converts today's accidental empty-vec pass into a deliberate, visible outcome.

## Rejected — option (b): runner-wrapping tests-pass.sh variant

Rejected: forces per-repo wrapper duplication around testaruda and leaves the TOML schema unable to express benign exit codes, pushing contract knowledge into shell scripts where each repo re-implements it.

## Process note

This extends the pipeline TOML schema ⇒ an **openspec change is REQUIRED before implementation**. The successor implementation ticket **wai-sdiu is blocked by wai-vi8x** and should reference this decision document.

## Evidence anchors

- `src/commands/pipeline/gates.rs:653-665` — `oracle_outcome`: any non-zero exit ⇒ `OracleOutcome::Failed`
- `src/commands/pipeline/gates.rs:471-514` — `run_oracle`: empty applicable set returns `Ok(empty failures)` silently
- `src/commands/pipeline/model.rs:80-93` — `OracleGate` struct to gain `tolerate_exit`
- `src/pipeline_wait.rs` — `WaitOutcome::ZeroChecks`, precedent for visible zero-check outcomes
