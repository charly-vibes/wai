# Design: add-feature-ship-gate

## Decision: dedicated `feature-ship` pipeline (option b)

The once-per-feature gate is a **pipeline run**, not a hook and not a detection
inside tdd-ro5: one `feature-ship` run per OpenSpec change, started deliberately
when the change's tickets are done. Its steps declare the feature oracles as
explicit-command oracle gates — machinery that already exists:

- `gates.rs::run_oracle` resolves `[steps.gate.oracles]` entries either by
  explicit `command` or from `.wai/resources/oracles/`, executes with a
  timeout, and on failure emits a gate failure naming the oracle
  ("Oracle '<name>' failed: ...") — exactly what the named-failure scenario
  requires.
- Pipelines are data templates (`src/templates/*.toml`) started with
  `wai pipeline start` and advanced through tiered gates (structural →
  procedural → oracle → approval), so the new pipeline adds a template plus a
  filing handoff in `gates.rs` — the same files wai-vqd8.12 already touches.
- Once-per-feature is guaranteed by **run granularity**: the run exists once
  per change because a human/agent starts it once, not because a heuristic
  guessed the moment.

Pipeline shape (contract, not implementation pin):

1. `complete` — completeness gate: no unchecked tasks in the change's
   `tasks.md`, no open bd tickets referencing the change; failure names the
   open items. This replaces "detect the last ticket" with an explicit check.
2. `frozen-core-check` — oracle `ah check` (G0, frozen core hash; derived
   scenarios may differ, core must not). Timeout ~300s.
3. `e2e` — oracle `just e2e` (G11/G12: fresh-clone + quickstart, full suite in
   random order). Timeout budget ~1800s; a wedged e2e costs the budget, not the
   agent's patience (canon invariant 8 reasoning, as in add-run-wait-primitive).
4. `manual-scenarios` — approval-gated human step: run the signed spec's
   `manual: true` scenarios, record the sign-off. Stays human under any flag.
5. `ship` — record ship evidence; `openspec archive <change> --yes` runs as the
   effect of the passed gates, updating main specs. Archive-after-oracles is
   the ordering a hook could never give (see rejected option a).

Flag: shared with wai-vqd8.12 (off until wai-vqd8.21). Flag off = no feature-
ship gating behaviour anywhere (scenario 7); tdd-ro5 ship-close keeps today's
approval flow.

## Rejected options

### (a) openspec archive hook — rejected

The openspec CLI exposes **no hook facility**: `openspec archive --help` offers
only `-y/--skip-specs/--no-validate/--json/--store`; there is no plugin or hook
surface anywhere in the command list. A "hook" would have to wrap the CLI call
in a shell alias/script. That wrapper is (i) outside wai's execution path —
invisible to gates.rs, untestable in cargo test, unobservable to the run
ledger; (ii) unenforceable, since any agent can call `openspec archive`
directly and silently bypass it; and (iii) temporally wrong — a post-archive
hook fires after the ship, so it cannot block one. Nothing in a wai pipeline
invokes `openspec archive` today, so there is also no wai-side locus where such
a hook would fire deterministically.

### (c) tdd-ro5 ship-close detecting the last open task — rejected

"is my ticket the last open task of the change?" is a snapshot heuristic, and
the epic-orchestrator runs child tickets concurrently. Two tickets closing
near-simultaneously either both see "last" (feature oracles run twice, each
against a tree missing the sibling's not-yet-merged work — flaky red gate and
duplicated 30-minute e2e cost) or both see "not last" (the gate never runs).
It also folds a change-level question into a ticket-level pipeline: tdd-ro5
would need change bookkeeping it does not have, and a failing e2e would make
failure semantics ambiguous (did the ticket fail, or the feature?). Every
ticket would pay the detection cost to preserve a property (once-per-feature)
that detection cannot actually guarantee.

## The split

| | Per-ticket ship-close (tdd-ro5, wai-vqd8.12) | Feature-ship gate (this change) |
|---|---|---|
| Runs | once per ticket run | once per change |
| Oracles | tests pass; lane allowed at current level (wai-vqd8.10); metrics recorded; protected falsifiers unchanged (wai-vqd8.23); release-docs-fresh | `ah check` frozen core (G0); `just e2e` (G11/G12) |
| Preconditions | run's own artifacts | change complete (tasks + tickets closed); manual-scenario sign-off |
| On failure | blocks the ticket's ship | blocks the archive; e2e failure filed via wai-vqd8.25 |
| Feature oracles? | never | always |

Q8: the e2e oracle's failure output is handed to the shared wai-vqd8.25 filing
path — `bd create` with fingerprint = repo + finding kind + normalised
location, `found_by: e2e`, `escaped_from` when attributable; duplicate-
suppressed by note-append. The handoff lives in gates.rs behind the flag and
reuses the same filing helper as non-G7 escalation filing (one filing path in
wai, per wai-vqd8.25's contract).

Nightly e2e is explicitly out of scope: the protocol places nightly in the CI
loop (egrp-v0.3 flow diagram, "nightly e2e … → metrics → level changes"),
separate from feature ship. This pipeline runs only on deliberate start and
never schedules, owns, or requires a nightly run.

## Sequencing

wai-vqd8.12 consumes this design; the feature-ship filing handoff depends on
wai-vqd8.25's fingerprint path existing (or lands with it). The manual-
scenario step keeps approval regardless of the flag, so the gate can ship
behind the flag without waiting for the wai-vqd8.21 HITL go to stay safe.

## Five-lens self-review (rule-of-5 record)

- **Correctness**: scenarios pin the three required behaviours plus filing,
  completeness, manual sign-off, and flag-off; the archive runs only after
  gates pass, so a failing oracle can never ship (the named-failure scenario
  asserts the change is NOT archived). Filing is behind the flag, matching
  wai-vqd8.12's rollout.
- **Edge**: concurrent ticket closes — eliminated as a failure mode by run
  granularity (decision b vs c). Wedged e2e — bounded by oracle timeout
  budget. Change with open tasks — explicit completeness gate naming items,
  oracles never run (completeness scenario). Duplicate e2e failures —
  note-append via fingerprint (filing scenario).
- **Clarity**: the split is a table; each rejected option names the concrete
  mechanism that kills it (no hook surface in the CLI; race under concurrent
  children). Pipeline shape is a contract, not a pin, leaving wai-vqd8.12
  implementation freedom inside fixed semantics.
- **Structure**: reuses the existing oracle/gate machinery and template-data
  convention instead of adding a second gating mechanism; the delta is one
  ADDED requirement in a new `feature-ship-gate` capability, not edits to
  `orchestration-integrity` (which governs existing gate tiers, not this
  locus).
- **Excellence**: one filing path shared with escalations (no parallel e2e
  filing code); the gate makes the protocol's feature-ship row (ah check +
  just e2e → Arbiter ships) executable; flag-off leaves byte-identical
  today's behaviour, so the change is risk-free until the HITL go.
