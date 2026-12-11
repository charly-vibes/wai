# arbiter-metrics spec delta: Arbiter metrics store

## ADDED Requirements

### Requirement: Arbiter metrics event store

wai SHALL maintain an append-only event store at `.wai/metrics/events.jsonl`
as a git-tracked file: one JSON object per line, each carrying a monotone
`seq`, RFC3339 UTC `ts`, code-stamped `writer`, `run_id` / `repo` / `lane`
keys, an event `kind` with its `payload`, and a hash chain (`prev_sha256`,
`sha256`) over canonical line JSON. Event kinds: `gate_outcome`,
`canary_injected`, `canary_outcome`, `meta_finding`, `escape_recorded`,
`audit_sample`.

#### Scenario: Gate-path event flows into the aggregates

- **WHEN** `wai pipeline next` evaluates gates and appends a `gate_outcome`
  event (including a skip)
- **AND** `wai pipeline metrics` is subsequently invoked
- **THEN** the emitted aggregates reflect that event
- **AND** the event's `writer`, keys, and hash-chain fields were stamped by
  wai code at append time, not taken from agent input

#### Scenario: Direct hand-edit of the store is detected

- **WHEN** a line of the store is edited, removed, or reordered outside wai
- **AND** `wai pipeline metrics` runs
- **THEN** the command reports the store as tampered, naming the first line
  whose chain linkage fails
- **AND** no aggregates are emitted from the unverified chain
- **AND** the command exits nonzero

#### Scenario: Empty store yields empty aggregates, not an error

- **WHEN** the store is absent or eventless
- **AND** `wai pipeline metrics --json` runs
- **THEN** the command exits 0 with every aggregate zeroed and sample size 0

#### Scenario: Untracked store is reported

- **WHEN** a repository ignores `.wai/` without the `!.wai/metrics/`
  exception, or the store file is missing
- **AND** `wai doctor` runs
- **THEN** it reports the untracked or absent store with a fix suggestion

### Requirement: Event append validation

All events MUST be appended through a single validating chokepoint. A skip
outcome MUST carry its protecting ticket id and expiry (G2) or be rejected
with nothing written; a `found_by` / `escaped_from` value outside its enum,
or a missing provenance field, MUST be normalized to `unknown` and retained,
never dropped; incomplete envelopes and non-monotone `seq` MUST be rejected.

#### Scenario: Skip event without ticket and expiry is rejected

- **WHEN** a writer attempts to append a `gate_outcome` whose outcome is
  `skip` without a protecting ticket id and expiry
- **THEN** the chokepoint rejects the event and returns an error
- **AND** nothing is written to the store

#### Scenario: Unknown provenance is retained and counted

- **WHEN** the bd-export reader records an escape whose `escaped_from` is
  `unknown` or absent, or whose `found_by` is outside the enum or missing
- **THEN** the event is retained with provenance `unknown`
- **AND** the unknown-provenance bucket and its share are reported for that
  (repo × lane)
- **AND** the escape still counts in the denominator of the escape rate

### Requirement: Aggregates per (repo × lane)

`wai pipeline metrics` SHALL derive aggregates per (repo × lane) as a pure
fold over events at read time (never persisted as authoritative state):
escape rate over a stated window (default: last 50 ticket outcomes),
human-found share (`found_by: human`), META rate, active skip count and
skip-count delta (latest window minus previous equal-sized window, unexpired
skips only), and the sample size behind every figure.

#### Scenario: Skip-count erosion is visible per (repo × lane)

- **WHEN** gate evaluation records skip outcomes carrying ticket id and
  expiry across two consecutive windows for a (repo × lane)
- **THEN** the metrics report shows the active skip count and the
  skip-count delta between the latest and previous window

#### Scenario: Escape rate states its window

- **WHEN** `wai pipeline metrics` reports an escape rate
- **THEN** the output states the window used (default 50, or the
  `--window N` override) alongside the rate and its sample size

### Requirement: Recall per reviewer_model

The aggregates SHALL report recall per `reviewer_model` as canary hits over
canaries injected, with sample size. A model with no samples SHALL be listed
with sample size 0 and no recall figure, never omitted.

#### Scenario: Reviewer model with no canary samples is reported as such

- **WHEN** a `reviewer_model` recorded on reviews has zero canary outcomes
- **THEN** the recall report lists that model with sample size 0 instead of
  omitting it

### Requirement: META rate per reviewer_model and (repo × lane)

The aggregates SHALL report META rate per `reviewer_model` and per
(repo × lane) as META findings (canary misses, confirmed severity
downgrades) over reviews, with review counts.

#### Scenario: Confirmed downgrade counts toward META rate

- **WHEN** the G3 severity audit confirms a downgrade for a finding by a
  reviewer model and appends a `meta_finding`
- **THEN** the META rate rises for that `reviewer_model` and for that
  (repo × lane), with sample sizes updated

### Requirement: Writers are Arbiter code paths only

Metrics events SHALL be written exclusively by wai (Arbiter) code paths —
gate evaluation (`wai pipeline next`), the review-canary injector (spawn
path), the bd-export reader (`wai pipeline metrics refresh`), and audit
commands (the human supplies only the audit verdict). No other code path and
no CLI verb SHALL append events.

#### Scenario: No CLI surface appends raw metrics

- **WHEN** the `wai pipeline metrics --help` surface is inspected
- **THEN** it offers only read and refresh verbs
- **AND** no verb accepts raw event content to append

### Requirement: Metrics read surface and module location

wai SHALL expose `wai pipeline metrics [--json] [--window N]` — human
summary by default, machine-readable aggregates with `--json`, exit 0 on an
empty store — implemented in a new `src/commands/pipeline/metrics/` module,
not in `queries.rs`.

#### Scenario: JSON read surface is machine-consumable

- **WHEN** `wai pipeline metrics --json` runs against a populated store
- **THEN** the output carries, for every figure, its sample size and window
- **AND** the aggregate shape is stable for programmatic consumers (the
  level evaluator and the quality-ledger step)

### Requirement: Quality-ledger step references the store

The tdd-ro5 quality-ledger step (and its rendered pipeline copies) MUST
direct the agent to run `wai pipeline metrics --json` and cite the store's
values verbatim instead of producing or estimating quality numbers itself,
recording `metrics: unavailable` when the store is empty. The ledger keeps
narrative sections only; its gate remains structural.

#### Scenario: Ledger cites metrics instead of restating them

- **WHEN** the tdd-ro5 quality-ledger step prompt is read
- **THEN** it names `wai pipeline metrics --json` as the source of quality
  metrics
- **AND** it states that the agent must cite store values, or record
  `metrics: unavailable` when the store is empty, rather than computing or
  restating numbers

### Requirement: Autonomy levels consume aggregates read-only

The autonomy-level evaluator (wai-vqd8.9) SHALL consume the metrics JSON
aggregates read-only (one-way flow: events → aggregates → levels). The
metrics store SHALL NOT contain level state, promotion or demotion records,
or human overrides.

#### Scenario: Level evaluation leaves the store unchanged

- **WHEN** the level evaluator computes promotion or demotion for a
  (repo × lane)
- **THEN** it reads the metrics JSON output and writes only to level state
- **AND** the event store is unchanged by level evaluation
