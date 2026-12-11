# Design: add-arbiter-metrics-store

## Storage: tracked file, not `.wai/` runtime state

**Decision:** append-only JSONL at `.wai/metrics/events.jsonl`, **tracked in
git**, one JSON object per line, lines hash-chained. Aggregates are derived
on read and never persisted as authoritative state.

Rationale (weighed against the ticket's own criteria — must survive and be
diffable/auditable):

1. **Autonomy rides on these numbers.** Level promotion/demotion (EGRP L,
   wai-vqd8.9) gates shipping. Every movement of an escape rate must be
   attributable to the evidence that caused it. Git history is that audit
   trail, for free; `.wai`-ignored runtime state has none.
2. **Diffable means tamper-visible.** The EGRP design rule forbids players
   from being rewarded by numbers they report about themselves. An agent
   editing untracked state is invisible; editing a tracked file produces a
   reviewable diff *and* breaks the hash chain, which `wai pipeline metrics`
   verifies mechanically. Two independent detection layers, both cheap.
3. **Precedent in this repo.** Cross-session pipeline state
   (`.wai/pipeline-runs/*.yml`) is already tracked; `.wai/.gitignore` already
   manages the tracked-vs-runtime split (spawn checkpoints and logs are
   excluded, run state is committed). `.wai/metrics/` follows the same rule:
   evidence is committed, process-lifetime state is not.
4. **Fleet rollup later reads git, not sync.** Metrics are per (repo × lane);
   every event carries `repo` and `lane`, so a later fleet-level rollup reads
   per-repo stores without schema change.

Repos that ignore `.wai/` wholesale still get the guarantee via a gitignore
exception (`!.wai/metrics/`), checked by `wai doctor` (untracked or absent
store → suggestion), consistent with wai's self-healing conventions.

**Rejected alternatives:**

- *Untracked `.wai/` state* (like the `.pipeline-run` pointer): invisible
  tampering, no history — rejected; auditability is the point of the store.
- *Persisted aggregates file* (write aggregates next to events): a second
  authoritative copy that can drift or be hand-edited. Aggregates are a pure
  fold over events at read time — a JSONL scan is far below wai's latency
  budget for years of events, and single-source-of-truth beats caching here.
  The aggregate JSON shape is the contract, not a file.
- *SQLite/`:memory:` db*: not text-diffable in review, poor git ergonomics,
  heavyweight for an append-only log.
- *The agent-written quality ledger* (`wai add research "QUALITY LEDGER:
  ..."`): a self-report (EGRP design rule) and per-run prose that cannot hold
  cross-run aggregates. Demoted to narrative-only; see the ledger section.

## Schema

### Events (append-only)

Envelope, one JSON object per line:

```json
{"seq": 17, "ts": "2026-12-11T09:14:00Z",
 "writer": "gates::evaluate_gates",
 "run_id": "tdd-ro5-2026-12-11-arbiter-metrics", "repo": "wai", "lane": "design",
 "kind": "gate_outcome",
 "payload": {"step": "green", "gate": "tests-pass", "outcome": "pass"},
 "prev_sha256": "9f1c…", "sha256": "77ab…"}
```

- `seq` — 1-based, contiguous, monotone. `ts` — RFC3339 UTC.
- `writer` — dotted wai code-path id, stamped by code at append; never from
  agent input. `run_id` — nullable (bd-export escapes have no run).
- `repo` / `lane` — the metric keys; nullable only where genuinely unknown,
  in which case the event lands in the `unknown` side of that key's bucket,
  never dropped.
- `prev_sha256` / `sha256` — hash chain over canonical JSON of the previous
  line and of this line sans its own `sha256`. Appends hold the store lock
  (`flock`), so concurrent writers (gate evaluation and a refresh) serialize.

Event kinds and their writers:

| kind | payload (beyond envelope) | writer entry point |
|---|---|---|
| `gate_outcome` | `step`, `gate`, `outcome: pass\|fail\|skip`; skip additionally requires `ticket` + `expiry` (G2) | `wai pipeline next` → `orchestration/advance.rs` → `gates::evaluate_gates` |
| `canary_injected` | `canary_kind: review\|gate\|runner`, `defect_ref`, `checkpoint`, optional `reviewer_model` | review-canary injector in the spawn path (`wai pipeline spawn --lane review`) |
| `canary_outcome` | `canary_kind`, `verdict: hit\|miss`, `reviewer_model`, `independence` | gate evaluation / audit path comparing review findings to the injected defect |
| `meta_finding` | `source: canary_miss\|confirmed_downgrade`, `reviewer_model`, `finding_ref` | G3 severity-audit verdict path (verify step Arbiter code) |
| `escape_recorded` | `ticket`, `escaped_from: <id>\|none\|unknown`, `found_by: gate\|review\|agent\|human\|canary\|e2e\|unknown`, optional `frozen_scenario: bool` | bd-export reader (`wai pipeline metrics refresh`) |
| `audit_sample` | `ticket`, `verdict: good\|escaped`, `level`, `sampler` | audit command (human supplies only the verdict; wai writes the event) |

Append-time validation (chokepoint): envelope must be complete; a `skip`
outcome without `ticket` + `expiry` is rejected (G2); values outside the
`found_by` / `escaped_from` enums, or missing provenance fields, are
normalized to `unknown` and retained — unknown provenance is a counted
bucket, never a dropped event. Structural violations (missing `kind`,
non-monotone `seq`) are rejected.

### Aggregates (derived on read)

Pure fold over the events, recomputed on every read. Emitted by
`wai pipeline metrics` / `--json`; never persisted as state.

Per (repo × lane):

- `escape_rate` — escapes / closed ticket outcomes over a stated window;
  default **last 50** (grill Q7 thresholds — L1 promote < 3%, demote > 2% —
  are defined "over the last 50"); `--window N` overrides; window size is
  always stated in the output.
- `human_found_share` — `found_by: human` share over recorded escapes;
  `unknown` stays in the denominator and in its own bucket.
- `meta_rate` — META findings / reviews.
- `skip_count` (active, unexpired) and `skip_delta` — skips in the latest
  window minus skips in the previous equal-sized window.
- `unknown_provenance` — `{escaped_from_unknown, found_by_unknown}` counts
  and shares.
- Sample size behind every figure.

Per `reviewer_model`:

- `recall` — canary hits / canaries injected, with sample size; a model with
  no samples is reported with sample size 0 and no recall figure (never
  omitted — wai-vqd8.15 acceptance).
- `meta_rate` — META findings / reviews, with review count.

Empty store → all aggregates zeroed with sample size 0, exit 0. An empty
store is a valid observation ("nothing measured yet"), not an error.

## Writer/reader inventory

**Writers — Arbiter code paths only.** All appends funnel through one
`metrics::append()` chokepoint (envelope validation + hash chain + lock):

1. **Gate evaluation** — `wai pipeline next`
   (`src/commands/pipeline/orchestration/advance.rs` → `gates.rs::
   evaluate_gates`) writes `gate_outcome` (pass/fail/skip) and
   `canary_outcome` where a canary verdict is computable at gate time.
2. **Review-canary injector** — the spawn path (`src/pipeline_spawn.rs`,
   `orchestration/spawn.rs`) writes `canary_injected` when it plants the
   known defect into a copy of the review input (~1 of 20 reviews, at
   random, per Q9).
3. **bd-export reader** — `wai pipeline metrics refresh` reads the beads
   export (`bd export` JSONL), attributes escapes via `escaped_from` → the
   closed ticket's (repo × lane), and writes `escape_recorded` (wai-vqd8.8).
   Refresh is idempotent: events are keyed by ticket + export hash so
   re-reading an export does not duplicate escapes.
4. **Audit commands** — the G3 severity-audit verdict path writes
   `meta_finding`; audit-sample marking writes `audit_sample`. The human
   supplies only the verdict; wai writes the event — the auditor is the one
   player whose verdict is trusted input, and it is still recorded by code,
   not by hand-editing the file.

**Agents never write metrics.** Enforced three ways: no CLI verb accepts raw
event content (`metrics` exposes read + refresh only); the append API is
`pub(crate)`; the hash chain plus the tracked-file diff detect any
out-of-band edit. Agents *read* metrics (ledger step) — reading is the
intended surface.

**Readers:**

- `wai pipeline metrics [--json] [--window N]` — human summary / JSON
  aggregate contract (level evaluator and ledger step are programmatic
  consumers of the JSON shape).
- **Level evaluator** (wai-vqd8.9) — read-only, one-way flow
  events → aggregates → levels; the store never holds level state, overrides,
  or promotion records. Frozen-scenario-escape breaker input comes from
  `escape_recorded.frozen_scenario`; "main red > 24h" comes from runner
  state, outside this store.
- **`wai doctor`** — checks the store exists and is tracked.

## Module location: new `src/commands/pipeline/metrics/`, not queries.rs

`queries.rs` (744 lines) answers "what is the active run doing"
(list/current/show/gates/check/validate) — per-run state with run-lifetime
reads. The metrics store is cross-run evidence: different writers, different
readers, append-only discipline, its own tamper profile. New directory
module, mirroring the `orchestration/` precedent:

- `store.rs` — paths, append chokepoint, hash-chain verification, lock.
- `events.rs` — event types, enums, append-time validation.
- `aggregate.rs` — the pure fold (heavily unit-tested; no I/O).
- `bdexport.rs` — beads export → `escape_recorded` with provenance
  normalization (wai-vqd8.8).
- `cmd.rs` + `mod.rs` — command entry, human/JSON rendering.

## Quality-ledger step: references numbers, does not restate them

Template edit in `src/templates/tdd-ro5.toml` plus the rendered copies
(`.wai/resources/pipelines/tdd-ro5.toml`, `epic-autonomy-tdd-ro5.toml` —
one pass to avoid two template-scan test rounds). The quality-ledger step
prompt: run `wai pipeline metrics --json`; cite store values verbatim,
naming the command used; record `metrics: unavailable` when the store has
no aggregates; never compute or estimate quality numbers in the ledger.
The ledger keeps narrative sections (changed / verified / review / risks /
next) — those are legitimate self-reports about *what the agent did*; what
it may no longer self-report is *how good the work was*. The step's gate
stays structural (`min_artifacts`): no oracle validates ledger numbers,
because the numbers that matter are now read from the store, and a DEGRADED
flag (TypeSafe down) already flows through the verify step.

## Five-lens self-review record

Rule-of-5 pass over this design (DRAFT → CORRECTNESS → CLARITY → EDGE →
EXCELLENCE), with findings and resolutions applied before delivery:

- **DRAFT-001** (HIGH) — Initial draft persisted aggregates beside events
  (the assignment's "events + aggregates" read as two stores). Resolution:
  aggregates are the derived JSON contract, computed on read; removes the
  drift/tamper surface and keeps one source of truth. Persistence is a
  rendering concern (command output), not storage.
- **CORR-001** (HIGH) — Escape-rate window was left as generic "window N";
  grill Q7 thresholds are defined "over the last 50", so a default window
  must exist and be stated. Resolution: default 50, `--window N` override,
  window size always emitted with every rate.
- **CORR-002** (HIGH) — Hash-chain break on an edited store originally
  printed a warning and continued; a warning is ignorable, which rewards
  the edit. Resolution: chain failure names the first bad line, emits no
  aggregates, exits nonzero.
- **CLAR-001** (MEDIUM) — "Skip-count delta" was ambiguous (vs previous
  run? vs previous week?). Resolution: defined as latest-window skips minus
  previous equal-sized window, unexpired skips only, per (repo × lane).
- **EDGE-001** (MEDIUM) — Empty store could plausibly error ("no metrics").
  Resolution: empty is a valid observation — zeroed aggregates, sample size
  0, exit 0 (matches wai-vqd8.15's zero-sample requirement in spirit).
- **EDGE-002** (LOW) — Merge conflicts or line reordering could yield a
  store with valid-looking lines in the wrong order. Resolution: chain
  linkage catches reordering (prev_sha256 mismatch); `seq` must be
  contiguous; appends serialize under the store lock so concurrent gate and
  refresh writers cannot interleave partial lines.
- **EXCL-001** (MEDIUM) — Sequencing: wai-vqd8.8 lands the store, the
  gate-path writer, the bd-export reader, and the (repo × lane) aggregates;
  .15/.17 add canary and META aggregate kinds to the same fold; the
  template edit rides with vqd8.8 to avoid a second template-scan round
  (same reasoning as `add-run-wait-primitive` EXCL-001). No conflict with
  `add-run-wait-primitive`: that change touches `orchestration.rs` wait
  plumbing, this one touches advance/gates/spawn hooks and a new module.
- **EXCELLENCE note** — Writer inventory is deliberately enumerated as the
  four EGRP evidence sources (gate, canary, export, audit); any future
  writer (e.g. fleet rollup) extends the table and the spec delta rather
  than improvising a new path.
