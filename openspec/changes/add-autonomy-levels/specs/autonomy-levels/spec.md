# autonomy-levels spec delta: Autonomy levels per (repo × lane)

## ADDED Requirements

### Requirement: Level state storage

Autonomy level state for a (repo × lane) MUST live in a git-tracked TOML file
at `.wai/autonomy/<repo>__<lane>.toml` whose `repo` and `lane` fields
slug-match the filename. Schema: `level` (`L0`|`L1`|`L2`), optional
`promoted_at` / `demoted_at` (RFC3339 UTC), `reason`, optional `override`
(`level`, `by`, `at`). An absent file MUST be treated as implicit L0; invalid
state MUST fail safe; the metrics store MUST NOT contain level state.

#### Scenario: Absent state file is implicit L0

- **WHEN** no state file exists for a (repo × lane) and `wai autonomy status`
  or a ship-close evaluation runs
- **THEN** the level is reported as `L0` and no state file is created
- **AND** the first file write happens only on the first transition or
  override

#### Scenario: Invalid or hand-broken state fails safe

- **WHEN** a level file is unparseable, carries an unknown field, an
  out-of-range level, or a `repo`/`lane` inconsistent with its filename
- **THEN** `wai autonomy` commands report an error naming the file
- **AND** the lane-allowed oracle denies auto-ship for that lane (the human
  gate applies) until the file is fixed

#### Scenario: A transition is a one-file reviewable diff

- **WHEN** the evaluator or the override verb changes a level
- **THEN** exactly that lane's state file changes, carrying the new level,
  the transition timestamp, and a reason naming the triggering figures
- **AND** the tracked git diff is the audit trail of the level change

### Requirement: Evaluation cadence and read-only metrics consumption

Level evaluation MUST run in the ship-close path of `wai pipeline next` —
after the run's metrics events are appended, before the lane-allowed oracle
reads the level — and via `wai autonomy evaluate`, both entering the same
pure function over (metrics aggregates, level state, main-health record,
current time) that applies at most one transition. It MUST consume metrics
through the Arbiter aggregate fold, never by parsing the event store
directly, and MUST NOT mutate the store.

#### Scenario: Evaluation consumes aggregates without mutating the store

- **WHEN** an evaluation promotes or demotes a (repo × lane)
- **THEN** the metrics event store is byte-identical before and after
- **AND** the level state file is the only state evaluation writes

#### Scenario: Ship-close sees a fresh level, not a digest-time snapshot

- **WHEN** a ticket run reaches ship-close and its outcomes satisfy a
  transition
- **THEN** the transition is applied in the same advance path, before the
  lane-allowed oracle reads the level
- **AND** the oracle never gates on a stale level computed at digest-render
  time

#### Scenario: At most one transition per evaluation

- **WHEN** an evaluation runs against aggregates that satisfy several
  candidate transitions
- **THEN** exactly one transition (or none) is applied per evaluation

### Requirement: Promotion rules

Promotion windows count closed ticket outcomes attributed to the (repo × lane)
with timestamps after the last transition (store start if none), as emitted by
the metrics closed-outcome stream; `unknown`-bucket closes never count.
L0→L1 MUST require at least 20 such outcomes with 0 escapes among them.
L1→L2 MUST require at least 50 with escape rate below 3%. A lane under an
override promotes from the lowered level under the same rules.

#### Scenario: Promote after a clean record

- **WHEN** a (repo × lane) at L0 accumulates 20 closed ticket outcomes since
  its last transition with 0 escapes among them
- **THEN** the next evaluation promotes it to L1, setting `promoted_at` and a
  reason naming the counts
- **WHEN** a (repo × lane) at L1 accumulates 50 closed ticket outcomes since
  its last transition with escape rate below 3%
- **THEN** the next evaluation promotes it to L2

#### Scenario: Unknown-bucket closes never fund a promotion

- **WHEN** closed ticket outcomes land in the `unknown` side of the repo or
  lane key instead of this (repo × lane)
- **THEN** they do not count toward the promotion denominator or its escape
  count

### Requirement: Demotion rules and breakers

A (repo × lane) at L1 or L2 MUST be demoted one level when any of: (a) escape
rate above 2% over the rolling last min(50, n) closed outcomes with n ≥ 20;
(b) a frozen-scenario escape after the last transition; (c) main red over
24h — red-streak onset at least 24h old and after the last transition. Each
demotion MUST record a reason naming the trigger and raise a G7 digest item.
A consumed trigger MUST NOT fire again; each evaluation applies at most one
demotion.

#### Scenario: Demote on escape-rate breach

- **WHEN** the rolling window over the last min(50, n) closed outcomes (n ≥
  20) shows an escape rate above 2% for a (repo × lane) at L1 or L2
- **THEN** the next evaluation demotes it one level, records the rate and
  window in the reason, and raises a G7 item

#### Scenario: Demote on a frozen-scenario escape

- **WHEN** an `escape_recorded` event with `frozen_scenario: true` is
  attributed to a (repo × lane) after its last transition
- **THEN** the next evaluation demotes it one level and raises a G7 item

#### Scenario: Demote on main red over 24h

- **WHEN** the main-health record shows a red streak whose onset is at least
  24h old and later than the lane's last transition
- **THEN** the next evaluation demotes the (repo × lane) one level and raises
  a G7 item

#### Scenario: A consumed breaker does not re-fire

- **WHEN** the same frozen-scenario escape or red streak already caused a
  demotion and further evaluations run while no new trigger appears
- **THEN** no further demotion happens from that trigger
- **AND** a new trigger (a later frozen escape, or a green-then-red streak)
  fires again

### Requirement: Monotone human override

`wai autonomy lower <repo> <lane> [--to L<n>]` MUST be the only human
override verb. It MUST lower the level only: an attempt to set the current
level, or a higher one, MUST be rejected with an error naming the current
level; without `--to` it lowers one step (floor L0). The override MUST be
recorded in state as `override = {level, by, at}` and MUST count as a
transition: promotion windows restart from it. No verb may raise a level
directly; levels rise only through automatic promotion.

#### Scenario: Raising or holding is rejected

- **WHEN** `wai autonomy lower` is invoked with `--to` equal to or above the
  current level, or on a lane already at L0
- **THEN** the command exits nonzero with an error naming the current level
- **AND** the state file is unchanged

#### Scenario: Override lowers and is recorded

- **WHEN** a human runs `wai autonomy lower wai design --to L0` on a lane at
  L1
- **THEN** the state file records `level = "L0"` and
  `override = {level = "L0", by, at}` with a transition timestamp

#### Scenario: Promotion resumes from the lowered level

- **WHEN** a lane lowered by override later accumulates the promotion window
  (e.g. 20 clean outcomes since the override) 
- **THEN** automatic promotion proceeds from the lowered level under the
  normal rules
- **AND** the recorded override remains in state as the audit record of the
  human action

### Requirement: Main-health observation record

Main redness MUST be observed by running the tests-pass oracle on main's tip
— never a CI-status API — appending each observation (`ts`, `commit`,
`verdict`, `oracle`, `source`) to a git-tracked
`.wai/autonomy/main-health.jsonl` via `wai autonomy observe-main`; the
schedule is the CI loop's, never wai's. Evaluation MUST read the record
out-of-band and MUST NOT run the oracle inline. Stale (> 48h) or absent
observations MUST warn and MUST NOT trip the breaker.

#### Scenario: Observation is recorded and consumed

- **WHEN** `wai autonomy observe-main` runs the tests-pass oracle on main's
  tip and it exits nonzero
- **THEN** a red observation with the commit and timestamp is appended to
  `main-health.jsonl`
- **AND** a later evaluation derives the red streak from these observations

#### Scenario: Missing or stale observations warn without breaking

- **WHEN** `main-health.jsonl` is absent, or its newest observation is older
  than 48h
- **THEN** the main-red breaker does not fire
- **AND** `wai doctor` and the autonomy status surface the stale or missing
  watcher as a warning

### Requirement: Lane allowance at level

The ship-close lane-allowed oracle MUST consult the level mapping: at L0 only
the `afk` lane may ship without the human; at L1 `afk` plus `design` when the
run carries a red-test artifact; at L2 `afk` plus `design`. The `hitl` and
`r2` lanes MUST go to the human at every level, and any lane not named by the
mapping MUST be denied at every level (default-deny).

#### Scenario: Level mapping governs the design lane

- **WHEN** a `design`-lane run reaches ship-close
- **THEN** it auto-ships at L2, at L1 only with a red-test artifact in the
  run record, and never at L0

#### Scenario: hitl lane never auto-ships

- **WHEN** a `hitl` or `r2` lane run reaches ship-close at any level,
  including L2
- **THEN** the lane-allowed oracle denies auto-ship and the human gate
  applies

#### Scenario: Unknown lane defaults to the human

- **WHEN** a run of a lane not named by the mapping (e.g. a future lane)
  reaches ship-close
- **THEN** the lane-allowed oracle denies auto-ship at every level
