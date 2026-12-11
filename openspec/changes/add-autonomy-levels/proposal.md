# Change: Add autonomy levels per (repo × lane) (`wai autonomy`)

Tracked as: wai-vqd8.9 (P2, design; EGRP Q7/G8/L). Consumed by wai-vqd8.10
(slice 1: storage, transitions, thresholds, lane-allowed oracle) and
wai-vqd8.18 (slice 2: breakers, main-health watcher, monotone `lower` CLI).
Inputs: escape rate (wai-vqd8.8) and META rate (wai-vqd8.17) from the
wai-vqd8.28 metrics store, consumed read-only. The decision record and
rejected options live in [design.md](./design.md).

## Why

EGRP L makes autonomy earned, not granted: per (repo × lane), L0 starts at a
20% human audit sample, L1 drops to 10%, L2 to 5%; promotion and demotion are
automatic and the human can only lower a level (monotone rule). Q7 fixes the
thresholds — promote L0→L1 on 20 tickets with full Q3–Q5 closure evidence and
0 escapes, L1→L2 on 50 tickets with escape rate < 3%; demote on escape rate
> 2% over the last 50, a frozen-scenario escape, or main red > 24h — but
nothing specifies where level state lives, when evaluation runs, what watches
main redness, or how levels constrain which lanes may ship. Without those
decisions wai-vqd8.10/.18 cannot implement transitions that survive audit.

## What Changes

- **Storage: tracked per-(repo × lane) TOML** at
  `.wai/autonomy/<repo>__<lane>.toml` — `{level, promoted_at?, demoted_at?,
  reason, override?: {level, by, at}}`; absent file ≡ implicit L0; invalid
  files fail safe. Consistent with the metrics store: evidence that gates
  shipping is tracked and git-reviewed, never runtime-hidden state.
- **Evaluation cadence: ship-close** — the evaluator runs in the
  `wai pipeline next` advance path after metrics events are appended and
  before the lane-allowed oracle reads the level (`wai autonomy evaluate`
  re-enters the same pure function). One transition per evaluation.
- **Promotion/demotion per Q7**: promotion windows count outcomes since the
  last transition (20 clean → L1; 50 at < 3% → L2); demotion uses the rolling
  last-50 window (> 2%), plus two breakers — a frozen-scenario escape after
  the last transition, or main red > 24h — each firing once per trigger and
  raising a G7 digest item.
- **Breaker source: the tests-pass oracle on main**, appended by
  `wai autonomy observe-main` to a tracked `.wai/autonomy/main-health.jsonl`;
  the schedule is the CI loop's, evaluation reads it out-of-band and never
  runs the oracle inline. No CI-status API dependency.
- **Lane allowance**: L0 ships `afk` only; L1 adds `design` with a red-test
  artifact; L2 adds `design`. `hitl` and `r2` lanes (and any unmapped lane)
  go to the human at every level. Consumed by the feature-ship-gate's
  per-ticket ship-close oracle.
- **Monotone override**: `wai autonomy lower <repo> <lane> [--to L<n>]` —
  lowers only; raise/hold attempts error; the override is recorded in state
  and counts as a transition, after which normal promotion resumes from the
  lowered level.

Out of scope: implementation (wai-vqd8.10/.18); audit sampling rates
(audit reads level state; its own tickets); digest rendering; fleet-level
rollup across repos; META-rate thresholds (Q7's trigger set is exhaustive in
v0.3 — META is surfaced, not thresholded; a follow-up ticket if fleet data
justifies it); any change to the metrics store's contract (read-only
consumer).

## Impact

- **Affected specs:** new `autonomy-levels` capability (delta, ADDED only).
  No delta to `arbiter-metrics`: the JSON contract is unchanged; the
  evaluator consumes the same aggregate fold in-process (design.md).
- **Affected code (implementing tickets wai-vqd8.10/.18):** new
  `src/commands/autonomy/` module; `wai autonomy` subcommand group
  (`status`/`evaluate`/`lower`/`observe-main`) in `src/cli/subcommands.rs`;
  ship-close lane-allowed oracle in `src/commands/pipeline/gates.rs` reading
  level state; `wai doctor` check that `.wai/autonomy/` is tracked (and
  main-health observations fresh).
