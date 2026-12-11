# Design: add-autonomy-levels

Protocol anchors: EGRP v0.3 §G8 (breakers), §L (levels), grill decisions Q7
(threshold table), Q11 (META against reviewer and level). The metrics-store
design (`add-arbiter-metrics-store`) already fixed the numbers' home; this
design fixes where the *verdicts* live and how they move.

## Storage: tracked per-(repo × lane) TOML, not a registry, not runtime state

**Decision:** one git-tracked TOML per (repo × lane) at
`.wai/autonomy/<repo>__<lane>.toml`:

```toml
schema_version = 1
repo = "wai"                      # must slug-match the filename
lane = "afk"                      # must slug-match the filename
level = "L1"
promoted_at = "2026-12-11T09:14:00Z"   # absent until first promotion
demoted_at = "2026-12-01T18:00:00Z"    # absent until first demotion
reason = "promoted: 24 outcomes since last transition, 0 escapes"
[override]                        # absent until first human override
level = "L0"
by = "sasha"
at = "2026-12-10T18:00:00Z"
```

Slug rule: lowercase `[a-z0-9._-]`, other characters → `-`; a file whose
`repo`/`lane` fields do not slug-match its name is invalid (fails safe). An
absent file is implicitly L0 and is not created until the first transition or
override — an empty `.wai/autonomy/` is a valid observation, mirroring the
metrics store's empty-store stance. Last transition timestamp =
max(`promoted_at`, `demoted_at`, `override.at`).

Rationale:

1. **Auditability is the point.** Levels gate shipping. Every movement must
   be attributable; git history is that audit trail for free, exactly as the
   metrics store argued for `events.jsonl`. Untracked wai state has none.
2. **One file per lane keeps transitions diffable.** A promotion diff touches
   one small file and reads as "wai::afk → L1, because 24 clean outcomes".
   Review sees the verdict and its cause in one hunk.
3. **Concurrency without a global lock.** Ship-close evaluations serialize
   per lane file (`flock`), the same discipline as the metrics append
   chokepoint; a single registry file would make every lane's transition
   contend on one lock and merge-conflict when two lanes transition in
   parallel (the epic-orchestrator runs children concurrently).
4. **Precedent and fleet path.** `.wai/.gitignore` already splits tracked
   evidence from process-lifetime state (run state committed, spawn
   checkpoints ignored); `.wai/autonomy/` is evidence, so tracked. Repos that
   ignore `.wai/` wholesale need the `!.wai/autonomy/` exception, checked by
   `wai doctor` like the metrics exception. Per-repo files keyed
   `repo__lane` let a later fleet rollup glob across checkouts unchanged.

**Rejected alternatives:**

- *One registry file* (`.wai/autonomy/levels.toml`): global lock contention
  and merge conflicts under concurrent lane transitions; diffs for one lane's
  move bury other lanes' entries. Rejected on 2–3 above.
- *Untracked wai state* (like the `.pipeline-run` pointer): invisible
  tampering, no history — rejected for the same reason the metrics store
  rejected it; autonomy verdicts are exactly the "numbers players are
  rewarded by" that must be reviewable.
- *Level state inside the metrics store*: explicitly forbidden by that
  design's read-only contract ("the store never holds level state, overrides,
  or promotion records"); also would mix append-only evidence with mutable
  verdicts and break the hash chain's meaning.
- *Hash-chained level files*: the chain belongs to the high-volume evidence
  store. Level files are low-volume, every transition is a human-reviewable
  git diff, and the monotone CLI leaves no legitimate way to jump levels —
  a hand-edit is a visible diff plus a schema-rejected file (unknown fields,
  out-of-range level, name mismatch all fail safe). Chain machinery here
  would be a second convention for no added detection.

## Evaluation cadence: ship-close, not digest, not human-run

**Decision:** evaluation runs in the `wai pipeline next` advance path at
ship-close — after the run's metrics events are appended, before the
lane-allowed oracle reads the level — and via `wai autonomy evaluate`, which
re-enters the same pure function (for CI, debugging, and the digest). It is a
pure decision over (aggregates, level state, main-health record, now) with at
most one transition per evaluation, and it consumes metrics through the
aggregate fold: the same computation `wai pipeline metrics` exposes, called
in-process with a since-transition window (promotion) and a frozen-scenario
filter (breaker). Autonomy code never parses `events.jsonl` and never writes
it; the JSON contract is unchanged.

Rationale:

1. **Freshness at the only moment it matters.** Ship-close is where the
   level gates shipping (lane-allowed oracle, feature-ship-gate's per-ticket
   list). Evaluating there means the oracle reads the level reflecting the
   outcomes just recorded — including an escape the bd-export refresh just
   attributed. A digest-time snapshot can be hours stale, and a lane could
   ship under rules computed from old aggregates.
2. **Levels must self-run.** The protocol's contract with the human is "you
   never approve individual runs" — autonomy cannot depend on a human
   remembering `wai autonomy evaluate` or on digest rendering happening.
   The explicit verb exists for entry, not as the cadence.
3. **Ship-close is already an Arbiter code path** (`gates.rs`), so no new
   trigger infrastructure; `wai pipeline metrics refresh` is idempotent and
   runs before the fold so the decision sees the latest export.

**Rejected alternatives:** *on digest render* — async, human-facing, stale by
construction at gate time (1); *explicit verb only* — autonomy by human
memory violates the protocol (2).

**Coordination note (metrics layering):** the since-transition window and
frozen-scenario filter are parameterizations of the existing pure fold in
`metrics::aggregate`, not a JSON-contract change; if a remote consumer later
needs them, they graduate to a `--since` flag as a follow-up. wai-vqd8.8's
fold API must accept the filters — flagged in tasks.md.

## Promotion/demotion rules (Q7, made computable)

| Move | Condition (per repo × lane) | Window |
|---|---|---|
| L0→L1 | ≥ 20 closed outcomes, 0 escapes | since last transition (store start if none) |
| L1→L2 | ≥ 50 closed outcomes, rate < 3% | since last transition |
| demote | rate > 2% (n ≥ 20) | rolling last min(50, n) outcomes |
| demote | frozen-scenario escape after last transition | event stream |
| demote | main red > 24h, onset after last transition | main-health record |

Closed outcomes = the metrics aggregates' closed-ticket-outcome stream for
that (repo × lane) — by construction G10-evidenced closes (the export reader
attributes gated closes); `unknown`-bucket closes sit in their own bucket and
never fund a promotion denominator. "Full Q3–Q5 evidence" is therefore
operationalized as *counted by that stream*: unevidenced closes are blocked
at close time by the G10 hooks and never enter it.

**Asymmetric windows — decision.** Promotion counts outcomes *since the last
transition*; demotion uses the *rolling* last-50. Two reasons:

1. **Hysteresis.** With both sides rolling, a rate stuck in (2%, 3%) — above
   the demote line, below the promote line — oscillates a lane between L1 and
   L2 on consecutive ships, one digest item per flip. Since-transition
   promotion means a demoted lane must *re-earn* on outcomes closed at the
   lower level; a rolling demotion keeps recent failures visible so a
   still-leaking lane keeps falling (bounded: one level per evaluation, G7
   item each, floor L0 — protective, not thrash).
2. **Faithful reading of Q7.** "50 tickets, escape rate < 3%" reads naturally
   as the experience gained *at* the level; "demote when > 2% over the last
   50" is explicitly a rolling window.

Integer check at the full window: 1 escape in 50 = 2% — no promote (< 3%
holds), no demote (> 2% fails): a tolerated band, per Q7. Below 20 outcomes
no rate-based demotion fires (rates are noise under the promotion floor);
breakers still apply.

**Breaker consumption semantics.** A breaker fires once per trigger:
comparisons run against the last-transition timestamp, so the frozen escape
that caused Monday's demotion cannot re-demote on Tuesday; a *new* frozen
escape, or a green-then-red streak, fires again. `frozen_scenario: true` is
positive evidence only — an absent flag never trips the breaker.

## Breaker: what watches main redness

**Decision:** the tests-pass oracle (the repo's own test command, the same
oracle the gates resolve from `.wai/resources/oracles/`) executed against
main's tip, appended by `wai autonomy observe-main` as one JSON object per
observation to a tracked `.wai/autonomy/main-health.jsonl` (`ts`, `commit`,
`verdict: red|green`, `oracle`, `source`). Red-since = the first red
observation after the last green; the breaker condition is
`now − red_since ≥ 24h ∧ red_since > last_transition`. The schedule is the
repo's CI loop's (recommended at least nightly, so 24h detection works with
at most one day of lag — an accepted limitation stated in terms of
observation timestamps, not wall-clock promises). Evaluation reads the
record out-of-band at evaluation time and never runs the oracle inline: an
inline main-suite run would stall the advance path for minutes. Stale (> 48h)
or absent observations warn via `wai doctor` and the status/digest and never
trip the breaker — a watcher outage must not punish honest lanes, and the
escape-rate rules still protect.

**Rejected alternatives:** *CI-status API* (GitHub checks): network + token
dependency against wai's offline-first constraint, heterogeneous per repo,
and it measures CI's opinion rather than the oracle wai actually gates on.
*Inline oracle at evaluation time*: turns every ship-close into a full main
test run; latency and duplicate cost for information a scheduled observer
already provides. *Digest-time evaluation of the breaker*: same staleness
argument as the cadence section.

## Interaction with hitl/R2 and the feature-ship gate

Levels modulate *which lanes may ship without the human*; they never convert
a human-mandatory action into an automatic one:

| Level | Audit sample | Lanes that auto-ship |
|---|---|---|
| L0 | 20% | `afk` |
| L1 | 10% | `afk`; `design` with a red-test artifact in the run record |
| L2 | 5% | `afk`; `design` |

`hitl` and `r2` lanes go to the human at every level (G7's closed escalation
list is not level-affected), and unmapped lanes default-deny — a future lane
must be added to the mapping deliberately, never by omission. The feature-
ship-gate's per-ticket ship-close already lists "lane allowed at the current
level (wai-vqd8.10)" as an oracle; this change is the source of that
mapping and adds no oracle of its own — the check is structural (read level
state, compare lane + red-test artifact presence), consistent with existing
gate tiers. The L1 red-test requirement reuses the run's recorded red-step
artifact (`min_artifacts`-style structural evidence), so the gate needs no
oracle run. Core-spec changes stay human per G7 regardless of level.

## Monotone override: one-time transition, not a persistent cap

**Decision:** `wai autonomy lower <repo> <lane> [--to L<n>]` lowers only —
equal or higher targets (and L0 without `--to`) error naming the current
level. The override is recorded in state (`override = {level, by, at}`,
`by` from git config, `--by` to override) and counts as a transition:
promotion windows restart from it, and normal promotion resumes from the
lowered level. The override record stays in the file as the audit trail of
the human action even after re-promotion.

Rationale: the monotone rule gives the human a one-way valve. A *persistent
cap* would need a second verb to lift — but any lifting verb is a raise,
which the rule forbids, so a cap is an un-liftable dead end: one nervous
`lower` would strand a lane at L0 forever, defeating the earned-autonomy
design. A one-time set keeps every human action strictly lowering while the
audit sample (20% at L0) is exactly the mechanism that re-earns trust with
evidence. The known limitation — an agent with shell access can invoke the
verb — is bounded: the action is recorded (`by`/`at`) and visible in the
digest, and raising stays impossible through any path.

## Module shape

New `src/commands/autonomy/` mirroring the `metrics/` precedent:
`state.rs` (TOML load/validate/save, slug rule, flock), `evaluate.rs` (the
pure transition function — heavily unit-tested, no I/O), `breakers.rs`
(main-health record + red-since derivation), `cmd.rs`/`mod.rs` (CLI:
`status`, `evaluate`, `lower`, `observe-main`). CLI group `wai autonomy` in
`src/cli/subcommands.rs`; ship-close lane-allowed oracle reads `state.rs`
from `gates.rs`. `wai doctor` checks the directory is tracked and the
main-health watcher is fresh.

## Five-lens self-review record

Rule-of-5 pass over this design (DRAFT → CORRECTNESS → CLARITY → EDGE →
EXCELLENCE), findings resolved before delivery:

- **DRAFT-001** (HIGH) — The override was first drafted as a persistent cap
  ("effective = min(computed, override.level)"). Under the monotone-only CLI
  no verb can lift a cap, stranding lanes at L0 forever. Resolution: override
  is a one-time transition; promotion resumes from the lowered level; the
  record remains as audit.
- **CORR-001** (HIGH) — With both promotion and demotion on the rolling
  last-50 window, a rate in (2%, 3%) oscillates L1↔L2 across consecutive
  ships. Resolution: promotion windows count outcomes since the last
  transition (hysteresis via re-earning); demotion stays rolling; one
  transition per evaluation bounds the rest.
- **CORR-002** (HIGH) — Breaker re-fire: the same frozen escape or the same
  red streak would demote again on every subsequent evaluation, cascading a
  lane to L0 on one event. Resolution: consumption marker = trigger
  timestamp vs last-transition timestamp; a new trigger fires again.
- **CORR-003** (MEDIUM) — "Main red > 24h" initially read as a CI-status API
  query, violating offline-first and gating on a source wai doesn't control.
  Resolution: tests-pass oracle on main's tip, CI-scheduled, recorded in
  tracked `main-health.jsonl`, consumed out-of-band.
- **CLAR-001** (MEDIUM) — "Full Q3–Q5 evidence" was left as prose. Resolution:
  operationalized as the metrics closed-outcome stream for the (repo × lane)
  — unevidenced closes are blocked by G10 hooks and never enter it;
  unknown-bucket closes explicitly never fund promotion.
- **CLAR-002** (LOW) — `promoted_at`/`demoted_at`/`override.at` could be read
  as three independent clocks. Resolution: defined last-transition = max of
  the three; all window/breaker comparisons name it.
- **EDGE-001** (MEDIUM) — Rate-based demotion on a partial window (n < 50)
  could demote on one early escape in three outcomes. Resolution: rate rules
  require n ≥ 20; below that only breakers apply.
- **EDGE-002** (MEDIUM) — Absent or stale main-health observations: treating
  unknown as red demotes on watcher outages; as green hides real redness.
  Resolution: unknown is neither — no breaker, but `wai doctor` and the
  digest warn, and the escape-rate rules still protect.
- **EDGE-003** (LOW) — Two distinct (repo, lane) keys slug-collapsing to one
  filename would silently merge state. Resolution: files carry their raw
  keys and must slug-match the filename; mismatch is invalid and fails safe.
- **EXCL-001** (MEDIUM) — Sequencing: slice 1 (wai-vqd8.10) needs only the
  escape-rate aggregates (wai-vqd8.8); the frozen-scenario filter consumes
  `escape_recorded.frozen_scenario` from the same store. The fold API must
  accept since/frozen filters — flagged to vqd8.8 as a tasks item, not a
  contract change. META rate (vqd8.17) is surfaced in status/digest but is
  deliberately not a threshold: Q7's demotion trigger set is exhaustive in
  v0.3; a threshold needs fleet baseline data (follow-up ticket). No file
  overlap with `add-feature-ship-gate` (templates + filing handoff there;
  new module + one oracle read here).
- **EXCL-002** (LOW) — Digest integration: demotions raise G7 items, so the
  digest must render them; rendering itself belongs to the digest tickets.
  This change only guarantees the item is recorded with its trigger named.
- **EXCELLENCE note** — The evaluator is a pure function of (aggregates,
  state, main-health, now): deterministic, table-driven tests for every
  transition (each of vqd8.10/.18's named red gates maps to one scenario),
  and the metrics store stays single-purpose evidence — verdicts live here,
  numbers live there, one-way flow between them.
