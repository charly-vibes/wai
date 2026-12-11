# Change: Add feature-ship gate (`ah check` + `just e2e` at the feature locus)

Tracked as: wai-vqd8.29 (DESIGN, lane design; consumed by wai-vqd8.12). Protocol:
EGRP v0.3 — Q1 (Arbiter ship-close), Q8 (e2e tier), G0 (frozen spec), G11/G12
(e2e probes at feature ship). The decision record and rejected options live in
[design.md](./design.md).

## Why

tdd-ro5 runs once per ticket, but "feature ship" is defined (CLRT-001) as the
archived OpenSpec change — a unit no per-ticket run can observe. A per-ticket
ship-close step cannot host a once-per-feature `ah check` / `just e2e` gate
without knowing whether its ticket completes the change, and inferring "last
open task" is racy under the epic-orchestrator's concurrent child tickets. The
feature-level oracles currently have no locus at all: nothing in wai runs them,
so a feature ships with no G0 spec-correspondence check and no G11/G12 e2e
probes unless a human remembers to run them by hand.

## What Changes

- **Decision: a dedicated `feature-ship` pipeline** — one run per OpenSpec
  change, started deliberately when the change's tickets are done. Once-per-
  feature comes from run granularity, not from detection inside tdd-ro5.
- **Split of oracles** (detail in design.md):
  - *Per-ticket ship-close* (tdd-ro5, unchanged in scope): tests pass, lane
    allowed at the current level (wai-vqd8.10), metrics recorded, protected
    falsifiers unchanged (wai-vqd8.23), release-docs-fresh. Never runs `ah
    check` or `just e2e`.
  - *Feature-ship oracles*: `ah check` against the frozen core (G0) and
    `just e2e` on the ship-candidate commit (G11/G12), declared as explicit-
    command oracle gates; plus a completeness precondition (change's tasks all
    closed) and the human sign-off of `manual: true` scenarios before archive.
- **Ship ordering restored**: the change is archived (`openspec archive`) only
  after the feature-ship oracles pass — the archive is the effect of a passed
  gate, not an unguarded manual step.
- **Q8 failure filing**: a failing e2e oracle blocks the ship and is filed as a
  bug through the wai-vqd8.25 fingerprint filing path (`bd create`,
  fingerprint = repo + finding kind + normalised location, `found_by: e2e`,
  `escaped_from` when attributable; duplicate suppressed by note-append).
- **Flag**: the gate ships behind the same flag as wai-vqd8.12 (off until the
  wai-vqd8.21 HITL go). Flag off = today's behaviour; nothing new runs.

Out of scope: implementation (wai-vqd8.12), flipping the default flag
(wai-vqd8.21), nightly e2e (a CI concern — the protocol's CI loop, not the
feature-ship gate; this pipeline never schedules or requires it), and any
change to tdd-ro5's per-ticket oracle set.

## Impact

- **Affected specs:** `feature-ship-gate` (ADDED requirement: Feature Ship Gate)
- **Affected code (implementing ticket wai-vqd8.12):** new pipeline template
  `src/templates/feature-ship.toml`; `src/commands/pipeline/gates.rs` (oracle-
  failure → fingerprint filing handoff); pipeline registration/help surfaces
  that name pipelines today (`src/help.rs`, `src/commands/pipeline/setup.rs`,
  doctor pipeline checks); CLAUDE.md pipelines table refreshed via `wai init`,
  never hand-edited (managed block).
