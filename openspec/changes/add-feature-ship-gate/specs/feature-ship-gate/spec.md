## ADDED Requirements

### Requirement: Feature Ship Gate Locus

The once-per-feature ship gate MUST run in a dedicated `feature-ship` pipeline
run — one run per OpenSpec change, started deliberately after the change's
tickets are done. No per-ticket pipeline step MUST run the feature-ship
oracles; tdd-ro5 ship-close evaluates only its per-ticket oracles regardless
of whether its ticket happens to complete the change.

#### Scenario: Per-ticket ship-close never runs feature oracles

- **WHEN** a tdd-ro5 run reaches ship-close for a ticket whose change still has
  open tasks — the normal mid-feature case
- **THEN** ship-close evaluates only the per-ticket oracles (tests pass, lane
  allowed at the current level, metrics recorded, protected falsifiers
  unchanged, release-docs-fresh)
- **AND** no `ah check` or `just e2e` invocation occurs from the ticket run

### Requirement: Feature Ship Oracles and Ship Ordering

A `feature-ship` run MUST gate the ship on exactly two automated oracles,
declared as explicit-command oracle gates: `ah check` against the frozen core
(G0) and `just e2e` on the ship-candidate commit (G11/G12). A failed oracle
MUST block the run with a gate-failure message naming the failing oracle. The
run MUST archive the change (`openspec archive`) only after every feature-ship
oracle has passed and the manual-scenario sign-off is recorded; a failed
oracle MUST leave the change unarchived.

#### Scenario: Gate passes and the ship proceeds

- **WHEN** a `feature-ship` run is started for a change whose tasks are all
  closed and whose bd tickets referencing the change are closed
- **AND** the `ah check` oracle passes against the frozen core
- **AND** the `just e2e` oracle passes on the ship-candidate commit
- **AND** the `manual: true` scenario sign-off is recorded
- **THEN** advancement reaches the ship step and the change is archived via
  `openspec archive`, updating the main specs

#### Scenario: Failing feature oracle blocks the ship and is named

- **WHEN** the `ah check` or `just e2e` oracle of a `feature-ship` run exits
  nonzero
- **THEN** advancement is blocked with a gate-failure message naming the
  failing oracle
- **AND** the change is NOT archived

### Requirement: Feature Ship Completeness Gate

A `feature-ship` run MUST block advancement while the change still has open
tasks — unchecked tasks in the change's `tasks.md` or open bd tickets
referencing the change — naming the open items, and MUST NOT run any
feature-ship oracle until the change is complete.

#### Scenario: Run with open tasks is blocked at the completeness gate

- **WHEN** a `feature-ship` run is started for a change with unchecked tasks in
  its `tasks.md` or open bd tickets referencing the change
- **THEN** advancement past the completeness gate is blocked, naming the open
  items
- **AND** no feature-ship oracle runs until the change is complete

### Requirement: Feature Ship e2e Failure Filing

A failing `just e2e` oracle MUST be filed through the shared fingerprint
filing path (wai-vqd8.25) as a bd ticket carrying `found_by: e2e` and
`escaped_from` when attributable, with fingerprint = repo + finding kind +
normalised location. An existing open ticket with the same fingerprint MUST
receive an appended note instead of a duplicate ticket.

#### Scenario: e2e failure is filed as a found_by e2e bug

- **WHEN** the `just e2e` oracle of a `feature-ship` run fails while the
  Arbiter flag is on
- **THEN** the failure is filed as a bd ticket via the wai-vqd8.25 fingerprint
  filing path, with `found_by: e2e` and `escaped_from` when attributable
- **AND** an existing open ticket with the same fingerprint receives an
  appended note instead of a duplicate ticket

### Requirement: Manual Scenario Sign-off at Feature Ship

The `manual: true` scenarios of the signed spec MUST be run by a human and the
sign-off recorded before the archive step can advance. The sign-off MUST
remain a human checkpoint that no flag removes.

#### Scenario: Manual scenarios are signed off before archive

- **manual**: true

- **WHEN** a `feature-ship` run reaches the manual-scenario step
- **THEN** a human runs the scenarios marked `manual: true` in the signed spec
  and records the sign-off before the archive step can advance

### Requirement: Feature Ship Flag and Scope

The feature-ship gate MUST ship behind the Arbiter flag shared with
wai-vqd8.12 (off by default); flag off MUST leave today's behaviour unchanged.
Nightly e2e is a CI concern and MUST NOT be owned, scheduled, or required by
this gate.

#### Scenario: Flag off leaves today's behaviour unchanged

- **WHEN** the Arbiter flag is off
- **THEN** no `feature-ship` gating behaviour exists: tdd-ro5 ship-close keeps
  its current approval flow and no feature oracles run anywhere in wai
