# Change: Add the Arbiter metrics store (`wai pipeline metrics`)

Tracked as: wai-vqd8.28 (P2, design). This change specifies only —
implementation slices: wai-vqd8.8 (escape rate + human-found share, slice 1),
wai-vqd8.15 (recall per reviewer_model), wai-vqd8.17 (META rate); the level
evaluator design wai-vqd8.9 consumes the aggregates.

## Why

EGRP G8 requires measured trust: escape rate per (repo × lane), recall per
reviewer_model, META rate, human-found share, and skip-count erosion, with
breakers on frozen-scenario escapes. Today those numbers appear in exactly one
place: the tdd-ro5 `quality-ledger` step, where the implementing agent writes
free text (`wai add research "QUALITY LEDGER: ..."`). That is a self-report,
forbidden by the EGRP design rule — "no player is rewarded for meeting
criteria it wrote itself or numbers it reported about itself" — and it is
per-run prose, while escape rate and recall are cross-run aggregates.

The other pointed-at location, `src/commands/pipeline/queries.rs` (744 lines:
list/current/show/gates/check/validate), reports the *active run's* state. A
metrics store is cross-run, append-only evidence with different writers, a
different tamper profile, and a read surface of its own; neither the ledger
nor queries.rs is a metrics home.

## What Changes

- **Append-only event store** at `.wai/metrics/events.jsonl` — a tracked,
  hash-chained JSONL file. One event per Arbiter observation: `gate_outcome`
  (incl. skips), `canary_injected`, `canary_outcome`, `meta_finding`,
  `escape_recorded` (beads provenance, `unknown` legal and counted),
  `audit_sample`.
- **Derived aggregates** — computed as a pure fold over events on every read,
  never persisted as authoritative state: per (repo × lane) escape rate
  (default window: last 50 ticket outcomes), human-found share, META rate,
  skip count + skip-count delta, unknown-provenance buckets; per
  reviewer_model recall (hits/injected with sample size) and META rate.
- **Writers: Arbiter code paths only.** Gate evaluation (`wai pipeline
  next`), the review-canary injector (spawn path), the bd-export reader
  (`wai pipeline metrics refresh`), and audit commands. Agents never write
  metrics: no raw-append CLI verb exists, the append API is `pub(crate)`,
  and every event is stamped by wai code with a hash chain — a hand-edit is
  detected and reported, not honored.
- **Read surface:** `wai pipeline metrics [--json]` (human summary and
  machine-readable aggregates) from a new `src/commands/pipeline/metrics/`
  module — not queries.rs.
- **Quality-ledger step** in tdd-ro5 (and rendered copies) cites
  `wai pipeline metrics` output instead of restating numbers; the agent-
  written ledger keeps narrative sections only.
- **Autonomy levels** (wai-vqd8.9) consume the JSON aggregates read-only;
  the metrics store never stores level state or overrides.

## Impact

- **Affected specs:** new `arbiter-metrics` capability (delta, ADDED only).
- **Affected code:** new `src/commands/pipeline/metrics/` module;
  `PipelineCommands` variant in `src/cli/subcommands.rs`; writer hooks in
  `src/commands/pipeline/gates.rs` / `orchestration/` (advance, spawn) and
  `src/pipeline_spawn.rs`; template edits `src/templates/tdd-ro5.toml` +
  rendered `.wai/resources/pipelines/` copies; `wai doctor` check that the
  store is tracked.
- **Out of scope:** implementation itself (wai-vqd8.8/.15/.17); autonomy
  levels, promotion/demotion and their storage (wai-vqd8.9); fleet-level
  rollup across repos (reads per-repo stores later; no schema change needed
  since every event already carries `repo` and `lane`); ddl-owned canaries
  (`ddl gates selftest`, runner canary — ddl writes its own events or files
  them via the same export path; wai owns review canaries and gate-path
  events).
