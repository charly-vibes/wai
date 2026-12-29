# Changelog

All notable changes to wai will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Calendar Versioning](https://calver.org/) (YYYY.M.MICRO).

## [Unreleased]

## [2026.12.3] - 2026-12-29

### Added

- **`wai agents-doc`**: prints the static version-locked agent guide
  (trigger line + always-on rules + orientation body) per the fleet's
  agents-doc contract (genesis-ucv8) — `ddl agents sync` captures it into
  `.ddl/agents/wai.md` and re-homes the WAI root block onto its `always`
  section.

## [2026.12.2] - 2026-12-12

### Added

- EGRP Arbiter gates for spawned-review pipelines (epic wai-vqd8, protocol
  EGRP v0.3): the pipeline, not the agent, decides from checked evidence.
  - **Findings + evidence levels**: review artifacts carry typed findings
    (`severity`, `status`, `evidence_level` E0–E3); a HIGH+ open finding
    blocks advancement only when its evidence is machine-checked (E1 quote
    at the cited location), never on prose claims alone.
  - **Non-vacuous review gate**: a review whose findings are all empty
    boilerplate no longer satisfies procedural review gates.
  - **Batch-review claim gate**: claiming a ticket requires a `ticket:<id>`-
    tagged artifact and a passing batch issue-review; a Pass-0 recheck at
    claim verifies `lane`, `estimate_minutes`, `files`, `base_commit`
    resolve and the ticket's files are unchanged since the base (stale or
    incomplete blocks, naming the field).
  - **Spawned review-lane gate**: review spawns must carry a distinct lane,
    model provenance, and a second reviewer on high-risk runs; overlap
    between two reviews surfaces agreed findings (E3).
  - **Falsifier verification**: the verify step runs each open E2 finding's
    falsifier (`command=… expect_fail_for=…`); a falsifier still failing at
    HEAD with the claimed reason confirms the finding, one passing at HEAD
    rejects it as not-E2. Falsifier test files are hash-locked — editing a
    protected file reopens the finding.
  - **Severity audit**: wai (not the reviewer) re-asks the severity question
    on all HIGH+ findings plus a 20% sample of the rest via the TypeSafe
    client; confirmed downgrades land in a per-run ledger. TypeSafe
    unavailable flags the run DEGRADED — never a silent pass.
  - **Skip ledger**: skip markers need a ticket id + expiry; the skip count
    may not grow without approval.

- Metrics store: append-only, hash-chained JSONL event log under
  `.wai/metrics/` with typed read surfaces —
  `wai pipeline metrics [--json] [--window N]` reports escape rate (by
  repo × lane, with `escaped_from`-unknown / missing-provenance buckets and
  human-found share), recall per reviewer model from canary outcomes
  (zero-sample models reported explicitly), and META rate from canary
  misses plus confirmed severity downgrades. `metrics-refresh` re-folds the
  store.

- Autonomy levels (L0/L1/L2 per repo × lane, tracked TOML state in
  `.wai/autonomy/`): promotion thresholds (20 tickets / 0 escapes → L1;
  50 tickets / <3% escapes → L2), demotion on a >2% escape rate or a
  breaker — main branch red over 24h or an escape on a frozen scenario.
  `wai autonomy status` prints the level, aggregates, and distance to the
  next threshold; `wai autonomy lower <repo> <lane>` lowers a level and is
  the only human override (raising is rejected).

- Audit sampling: at ship, wai draws an audit decision per shipped ticket
  (20% at L0, 10% at L1, 5% at L2) from an OS-seeded CSPRNG — no
  deterministic schedule, no readable seed. `wai audit verdict <ticket>
  good|escaped [--note]` records the human verdict on a sampled ticket;
  `escaped` files a bug with `found_by: human` and `escaped_from: <ticket>`
  (fingerprint de-duplicated — a repeat appends a note instead of a
  duplicate ticket).

- Escalation filing path: non-G7 escalations and e2e failures become
  tracker tickets with a `repo:kind:location` fingerprint; an existing open
  ticket with the same fingerprint gets a note instead of a duplicate.

- `wai init --no-commit`: scaffold without creating the initial commit;
  reinit honors `--name`; `wai new` prints the created project path
  (gh#48).

- `wai way typescript` guide topic (gh#62).

### Fixed

- `wai doctor` bridges genesis 0.17's `CheckStatus::NotApplicable` —
  summary counts, Advisory severity, dimmed dash icon (genesis-vibes 0.17).
- Doctor agent-config-sync check unified with `wai sync --status`,
  including the Claude Code settings sentinel (gh#21).
- `wai add --reviews` with a cwd-relative path now suggests `--file`
  instead of misusing the file as a directory, and reports the searched
  dir (gh#67, gh#50).
- `wai feedback` persists the error message to scratch and renders it in
  the GitHub issue body (gh#32).
- `wai pipeline init tdd-ro5` bundles the `tests-pass.sh` oracle script it
  references; the release-docs-fresh oracle is manifest-aware (gh#35).
- Compound command help for `wai pipeline approve/gates/check` and a
  start-time checkpoint hint (gh#69).
- Pre-push `ah check` runs the declared-backlog ratchet so backlog
  scenarios cannot regress silently.

### Changed

- Pipeline templates (epic-orchestrator, tdd-ro5, scientific-research)
  carry the new gates. Behavior changes on **re-initialized** pipelines
  only — installed template copies and in-flight runs are untouched until
  you run `wai pipeline init` again. Claims on the new templates need the
  batch-review + metadata evidence described above.
- CI pins pretender at 0.13.0 (was 0.7.0); `tests/workflows_test.rs` ctx
  helper updated for the new params gate.
- Dropped unused `indicatif` dependency.

## [2026.12.1] - 2026-12-01

### Added

- `wai pipeline spawn --lane <edit|test|...>`: spawn checkpoints now stamp
  the lane plus the active run id and current step; `spawn-resume` inherits
  the tie. New declarative gate `[steps.gate.procedural]
  require_distinct_tester = true` (editor≠tester, wai-2how) on the tdd-ro5
  green/refactor steps: advancement requires a run-tied `--lane test`
  checkpoint whose session differs from every editor lane and whose brief
  does not embed editor context. A lane-less run-tied checkpoint is
  rejected with re-spawn guidance; a test checkpoint missing its step stamp
  gets a failure naming that gap, and spawn warns at launch time
  (`gates_distinct_tester` module; dogfooded — the gate gated its own
  implementation run).

- `wai way testing` topic: facilitation guide for the recommended testing
  stack — Hegel ([hegel.dev](https://hegel.dev/)) for Rust property-based
  testing, Bombadil ([antithesishq/bombadil](https://github.com/antithesishq/bombadil))
  for web/terminal UI property testing, Kani
  ([model-checking.github.io/kani](https://model-checking.github.io/kani/))
  for Rust model checking, and testaruda as the exec harness. Detects
  existing `hegeltest`/`proptest`/`kani` usage to report current state.

- Doctor check `tdd-ro5-gate`: repos that opt into the `tdd-ro5` pipeline
  (`.wai/resources/pipelines/tdd-ro5.toml`) but lack the omp TTSR gate rule
  (`.omp/rules/tdd-ro5-gate.md`) now get a doctor warning, and `wai doctor
  --fix` installs the embedded rule so agent edits are nudged toward
  starting/resuming a pipeline run without a human instruction.

### Fixed

- Pipeline oracles honor their configured timeouts (timed-out oracles stop
  the process instead of running past the budget), and approval gates are
  evaluated before oracles so a pending human checkpoint no longer burns
  oracle wall-time first (sunset-mcw).

- `wai pipeline gates` printed "require review for N types" for procedural
  gates that do not require review — the line now renders only when
  `require_review` is set, so `require_distinct_tester` gates read honestly.

- Docs deploys on tag pushes: the `github-pages` environment policy allowed
  only `main`; tags now carry a `v*` pattern (wai-9gzj — fixed in the
  environment, no workflow change).

### Changed

- Dogfood workspace `tdd-ro5.toml` regenerated from the updated builtin
  (the operative template for runs in this repo).
- CI pins pretender at 0.13.0 (was 0.7.0); `tests/workflows_test.rs` ctx
  helper updated for the new params gate.

## [2026.11.17] - 2026-11-17

### Fixed

- Agent instructions no longer point at a file that no longer exists: the
  `WAI:START` block and the detailed `.wai/AGENTS.md` render their openspec
  pointer from the repo layout — `openspec/AGENTS.md` only when that legacy
  file is present, `openspec/config.yaml` plus the `.agents/skills/openspec-*`
  workflows for openspec 1.0+ layouts, `openspec/` otherwise.
  `openspec update` deletes `openspec/AGENTS.md`, so every migrated repo
  carried a dangling pointer (`wai-2q3f`).

### Changed

- Pre-commit is green again under the current toolchain: five pre-existing
  clippy findings fixed at the source (two allow attributes removed, none
  added), and the `ah` gate now runs a one-way ratchet
  (`scripts/ah_check_ratchet.py` + `scripts/ah-undeclared.txt`) over the
  declared-test backlog instead of failing on all 417 findings. Six findings
  were fixed outright (four orphan contracts from renamed scenarios, one
  duplicate scenario name). `wai-ycr5`.

## [2026.11.11] - 2026-11-11

### Changed

- Internal quality pass — no behavior changes: decomposed oversized modules and
  long functions across `src/` and `tests/` (add, matrix, plugin, sync,
  sync_core, status, init, pipeline orchestration, llm, doctor, search, close,
  ls, timeline, config, new, why/prompt, tutorial, reflect/context, handoff,
  freshness), switched `help` to data-driven tables, deduplicated lazy test
  clusters, replaced unwrap/expect with panic-context assertions, and dropped
  superseded post-split files.
- Regenerated the epic-orchestrator rendered-prompt baseline for the verifier
  cross-family-pair template change (deepseek-v4-flash default, kimi-k2.5
  deprecated) so `builtin_templates_render_byte_identical_to_baseline` is
  green again (wai-0l9m).

## [2026.10.19] - 2026-10-19

### Added

- **`wai pipeline spawn <command>` / `spawn-status` / `spawn-resume`** — canonical
  detached spawn wrapper (wai-tdnv): runs a timeout-budgeted detached process
  (checkpoint JSON under `.wai/pipeline-runs/spawns/`, gitignored), `spawn-status`
  probes pid liveness and the log tail in one line, `spawn-resume` re-attaches a
  checkpointed spawn without re-prompting the brief. The epic-orchestrator
  template's spawn step now requires the wrapper; manual incantations are a
  violation. Robustness: stdout/stderr are both dup'd to the log file (no
  >64KB pipe deadlock), budget-0 guarded, pid probed via /proc (no procps
  dependency), ENOENT mapped for the timeout binary.

## [2026.10.11] - 2026-10-19

### Added

- **`wai pipeline wait <pr> [--timeout <minutes>]`** — canonical blocking wait
  primitive (wai-63h9): blocks until a PR's checks reach a terminal state via
  gh's own watch mode (no poll loop written by the agent or by wai), emits
  exactly one summary line naming the PR, state, and check counts, and exits
  0 on pass (zero-checks PRs count as a terminal pass) / nonzero on check
  failure or timeout exhaustion; on timeout it makes a single re-query so
  the waiting agent never re-polls. The epic-orchestrator template's spawn
  step now requires the primitive for CI/worktree status waits and names
  free-form `sleep <N>` poll loops as a violation (baseline: 539 sleep-poll
  commands, ~53h blocked wall-clock in one week).

## [2026.10.10] - 2026-10-13

### Added

- **Artifact-manifest gates on ship-class steps** — the `epic-orchestrator` `ship`
  step and the `tdd-ro5` `green`/`refactor`/`ship-close` steps now declare
  structural artifact gates, so a run cannot advance past implementation or
  shipping without a step-tagged artifact (the 2026-10-05 RED-violation class);
  `ship-close` records a SHIP artifact by construction.
- **Gate bypass telemetry** — `wai pipeline bypass <reason>` records a
  timestamped, machine-readable entry in the active run's ledger (hooks cannot
  self-record `--no-verify`); `wai pipeline status` surfaces the bypass count
  and last disclosed reason. Ledger-only, not enforcement.
- **Verifier evidence contract** — the `epic-orchestrator` verify step ships a
  `verify-evidence` oracle: a review artifact may record CONFIRM only when it
  cites the artifacts it read and includes fresh test-run output; evidence
  gaps resolve to REVIEW_REQUIRED, and single-model degradation is always
  REVIEW_REQUIRED.
- **Cross-agent collision surfacing** — `wai prime` (and `wai pipeline next`)
  warn on heuristic collision signals: agent-provenance stash entries
  (`<agent> WIP`, "parked", "owns") and unexpired agent lock-files under
  `.wai/`. Advisory only, silent when green.

## [2026.10.9] - 2026-10-09

### Added

- **Resume-the-orchestration directives** — when a pipeline run is active mid-flight,
  `wai prime` now surfaces `→ Resume the orchestration: wai pipeline next` (and
  suppresses the misleading `Suggested next: bd show` epics-flow suggestion), and
  `wai sync` emits the same breadcrumb after a successful sync — agents mid-run are
  steered back to the pipeline instead of being nudged toward ad-hoc work.

### Fixed

- **`wai init` refuses to green-light a corrupt config** — re-init on an uninitialized
  but malformed `.wai/config.toml` now hard-fails with the config-error envelope (exit 1,
  remediation suggests `wai doctor`) instead of returning `ok:true` while leaving the
  corruption untouched; parseable configs keep the normal already-initialized flow
  (found by evallerina eval recording, evallerina-00n).

## [2026.10.5] - 2026-10-08

### Added

- **Epic-orchestrator pipeline** — new built-in `epic-orchestrator` template encoding
  the orchestrator + subagents pattern as an enforceable loop: claim → gates → brief →
  spawn → verify → ship → STOP, one ticket per advance (wai-t2ar).
- **Orchestrator run-state durability** — claim writes a per-ticket state file
  (`.wai/projects/<project>/runs/<ticket>.state`); every step boundary appends step id
  + HEAD sha; retry-entry drift check refuses unaccounted HEAD advances (mid-run
  advances are expected, never flagged); retry resumes from the last completed gate;
  spawn refuses without the state file (wai-wvjz).
- **Orchestrator brief format** — the brief step now mandates `## Why` (delegation
  rationale), `## Completion criteria` (runnable commands, exit 0 = done), and
  `## Spawn model` (context ceiling as a % of the live model window; fixed token
  counts are invalid); the spawn step refuses without a committed brief (wai-3eo0).
- **Isolation-based verify step** — verification spawns a named read-only verifier
  session (`subagent:<ticket>:verify`) cross-checking the implementor's report vs
  `git log` and vs ticket-tracker state; a contradiction blocks ship; single-model
  setups degrade to lead-side checks (non-blocking) (wai-979g).
- **Bundled tests-pass oracle** — `wai pipeline init epic-orchestrator` scaffolds the
  `tests-pass` evidence oracle out of the box instead of blocking at verify/ship
  (wai-lqdr).
- **Template shared-block mechanism** — `[[blocks]]` tables + `{{block:name}}`
  references resolved at load time with fail-loudly validation (unknown, malformed,
  duplicate, cyclic); a committed byte-identity ratchet proves rendered prompts are
  unchanged (wai-vsn6).
- **Epic-orchestrator integration tests + docs** — suite walking a simulated ticket
  through claim→brief→state asserting the state-file contract; `docs/src/concepts/
pipelines.md` documents usage, the state file, refusal conditions, and degradation
  behavior (wai-hr0w).

### Fixed

- Portable shell output in `wai project use` (wai-sib1, PR #40).
- Replace `bail!` in expression position with `Err(miette!)` for newer rustc
  (PR #40).

## [2026.10.4] - 2026-10-05

### Added

- **Pipeline close enforcement** — `wai close` refuses while a pipeline run
  is mid-flight, with a `--force` escape hatch (wai-csgb).
- **Prime adopt/resume gate** — session start adopts or resumes a mid-flight
  pipeline run instead of ignoring it; prime output carries a PIPELINE RUN
  managed block with JSON pipeline field (wai-vx02.1).
- **Stale-run GC** — `wai doctor` flags stale pipeline runs and
  `wai pipeline gc` quarantines them to `pipeline-runs/stale/` (never
  deletes); configurable `pipeline.staleDays` (default 14) (wai-vx02.2).
- **Epic run tree** — `wai pipeline start <pipeline> --epic=<id>` creates a
  parent run that discovers ready children via beads, records child run ids,
  blocks parent advance while children are mid-flight, and renders the tree
  in `wai pipeline current --json` (wai-vx02.3).
- **Inter-child handoff artifacts** — `wai handoff create` records the doc
  path on the active pipeline run; the epic tree marks terminal children
  handoff-ready and surfaces the prior sibling's handoff artifact path in
  `pipeline current` output (wai-vx02.5).
- **Ship-close approval + release oracle** — the tdd-ro5 template blocks
  ship-close on an explicit human checkpoint (`wai pipeline approve`) and a
  release-docs-fresh oracle (CHANGELOG heading == Cargo.toml version, docs/
  clean); `wai pipeline init` ships the oracle script (wai-vx02.4).

### Fixed

- `wai search` rejects invalid values for the `--type` filter (wai-cmej).
- `wai search --json` results are capped at the display limit (wai-005m).
- Docs deploy: upload artifact from `docs/_book` (mdbook 0.5 fallout) and
  skip archived specs without `spec.md` in the spec-copy step.

## [2026.10.3] - 2026-10-03

### Added

- **Update-check wired** — installed binaries now surface new-release
  notices (`CARGO_PKG_NAME` crate name correctly resolved).
- **Versioned docs deploy** — `v*` tags trigger a generated release-status
  page; openspec specs deploy into the book with a Design Specs section.
- **Ecosystem landing page** — cross-linked from the book and README.
- **Pinned ecosystem installs** — `versions.ddl.toml` pins the §4 dogfood
  matrix tool versions used by CI.

### Changed

- **genesis-vibes 0.8 → 0.11** — managed blocks regenerated by `wai init`
  / `wai sync` now carry provenance footers, and genesis drift detection
  is active. Ratified floor: 0.10 (update-check hardening +
  `lefthook::ensure_command_wired`), 0.11 adds the provenance footer.
- **beads embedded** — issue tracking switched to embedded bd (`no-db`):
  `issues.jsonl` in git is the sync mechanism; `bd dolt push/pull` is
  forbidden in integration blocks. Schema reconciled v32 → v66.
- **pre-commit gates staged files** — pretender pinned 0.6.0 → 0.7.0 and
  the pre-commit hook now runs `--mode gate` on staged files, blocking
  new threshold violations at commit time (previously advisory-only).
- **Dogfood managed blocks regenerated** with provenance footers.
- Internal: oversized modules decomposed below gate thresholds
  (managed_block, doctor, commands, phase, pipeline, cli, why, resource,
  way) — no behavior change.

### Fixed

- **rustc 1.99 compatibility** — `semicolon_in_expressions_from_macros`
  hard errors resolved across 10 files (`miette::bail!` in expression
  position), plus one further `bail!`-as-match-arm site flagged by newer
  CI rustc as `semicolon_in_expressions_from_non_local_macros`.
- **CI** — bd tarball extraction to temp dir (README/LICENSE clobbered
  the checkout); job timeout raised to 30min; dogfood matrix installs
  wired with pinned versions; `bd smoke` uses `--version`.
- Matrix decide snapshot skips directories in `designs/` (test fix).
- Update notice suppressed in integration test helpers.

## [2026.9.28] - 2026-09-28

### Added

- **Decision matrix** (openspec `add-decision-matrix`): first-class
  representation of the Design in Practice deliberation artifact at
  `.wai/projects/<project>/designs/matrix/`. New `wai matrix` command group:
  `init`, `criterion add`, `approach add`, `decide`, `lint`, `render`.
  Design → plan phase gate requires a decided, current matrix (opt-in —
  projects without a matrix are never gated). `wai status` shows matrix
  progress during the design phase; `wai close` handoffs include the
  decision, rationale, and links. See [Decision Matrix](docs/src/concepts/decision-matrix.md).
- **Project artifact completeness check** — `wai way` now scans
  `.wai/projects/<project>/{research,handoffs,designs,plans,reviews}/` for
  stub documents (frontmatter plus <5 body lines), except single-line
  structured records (`UPPERCASE-KEY: ...`). Surfaces findings that would
  otherwise evaporate between sessions (wai-vdg6).
- **Prior context on prime** — `wai prime` now lists the 5 newest
  research/design/review docs of the active project (text and `--json`
  payload parity), sorted chronologically by filename. Stops agents from
  re-running identical investigations (wai-xt9o).

### Fixed

- **16 clippy errors** resolved across source and tests; CI clippy check
  now includes test targets.

### Changed

- **Dependabot** enabled for cargo and GitHub Actions dependencies.

## [2026.8.5] - 2026-08-05

### Added

- **Plugin trust model** — repository plugin hooks are now gated by
  explicit approval with SHA-256 digest verification (SEC-1 RCE fix).
  New commands: `wai plugin trust`, `wai plugin trust --list`,
  `wai plugin trust --revoke`.
- **genesis CLI ergonomics** — adopted `CliVerbosity`/`CliFormat` from
  genesis v0.6; `--human` flag for machine-readable commands.
- **pretender.toml integration** — `wai doctor` detects and validates
  `pretender.toml`; integrated into lefthook and CI (doctor check runs
  outside CI, `pretender check --diff-only` is the CI gate).

### Changed

- **genesis v0.6.0 envelope API** — local doctor types
  (`CheckResult`/`DoctorHealthSummary`/`Status`) replaced by
  `genesis::doctor` types; all `--json` output uses the shared envelope.

### Fixed

- **doctor `--fix`** now resolves managed-block staleness automatically.
- **Pipeline run tracking** consolidated to a single `.last-run` pointer
  (`.pipeline-run` dual-file removed).
- **plugin hook timeout deadlock** — `execute_hook` uses `try_wait()`
  instead of blocking `wait()` (wai-qqlt).
- **Help/docs**: documented `--reviews` flag for `wai add review`,
  default search root (`$HOME`) for `wai ls`, removed phantom
  `wai init --update` references.
- **crates.io publish** — skill templates embedded in `src/` so
  `cargo publish` verifies the packaged tarball.

## [2026.7.31] - 2026-07-31

### Added

- **Full genesis v0.4.0 adoption** — all 14 genesis modules now adopted:
  - `discovery` — wai registers in `.genesis/tools.toml` during `wai init`
  - `aix` — AIX artifact generation via `examples/gen-aix.rs`; run `just aix-gen`
  - `fixture` — shared `Fixture` builder for test environments
  - `cli`, `doctor`, `status`, `scaffold` — adopted this cycle
- **`just aix-gen`** — regenerate `llms.txt` and `llm.txt` from tool metadata
- **Fixture tests** — `tests/genesis_fixture_test.rs` demonstrates genesis::fixture::Fixture pattern

### Changed

- **llms.txt / llm.txt** — now generated from `examples/gen-aix.rs` instead of manually maintained

---

## [2026.7.29] - 2026-07-29

### Added

- **Pi session hook check** — `wai doctor` now reports whether the project
  runs `wai prime` at pi's `session_start` via `.pi/extensions/`, mirroring
  the existing Claude Code SessionStart check for pi users. Omitted when no
  `.pi/` directory exists (systems without pi stay green).
- **Pipeline utilization check** — `wai doctor` warns when AGENTS.md/CLAUDE.md
  contain manual TDD+Ro5 cycle instructions alongside an equivalent pipeline,
  nudging agents to prefer `wai pipeline start`.
- **Prime Pipelines section** — `wai prime` now surfaces active pipeline runs
  (step N/M + next command) and lists installed pipelines with a phase-gated
  start suggestion, keeping orientation concise (1–3 lines).
- **Inline health summary** — `wai status` and `wai prime` now run doctor
  diagnostics inline and show a one-line summary when the workspace is not
  green (`⚠ N warning(s) — run wai doctor for details`). Silent when green.

### Changed

- **AGENTS.md/CLAUDE.md Quick Start** — now prefers `wai pipeline start`
  over manual TDD cycles for autonomous execution.
- **Managed block staleness fix** — `wai_block_content` no longer inserts a
  spurious `\n` after the `WAI:START` marker, matching the on-disk form
  produced by the genesis `BlockInjector`. A fresh `wai init` workspace is
  now doctor-green (0 warnings) instead of always reporting staleness.
- **`.wai/.gitignore`** — added `.last-run` (active pipeline run pointer,
  like `.pipeline-run`) to prevent git churn when `wai close` clears it.
- **Suite badge consistency** — all suite repos (pretender/espectacular/
  testaruda) now have consistent "tracked with wai" badges + WAI managed
  blocks; the wai-bdqw epic (9 children) is complete.

### Fixed

- **Stale pipeline-run pointer** — `wai close` now clears `.wai/.pipeline-run`
  and `.wai/resources/pipelines/.last-run` when the active pipeline run is
  complete (current_step >= total), so `wai status`/`wai prime` stop
  reporting a stale "PIPELINE ACTIVE ... complete" line. In-progress runs
  are left intact.

---

## [2026.7.28] - 2026-07-28

### Added

- **genesis adoption** — wai is now a consumer of the
  [genesis](https://github.com/charly-vibes/genesis) shared crate:
  - `genesis::suggestions` — typo detection and `SuggestionEngine` (was local
    `src/suggestions.rs`)
  - `genesis::managed_block` — `BlockInjector` for `<!-- WAI:START -->`/`<!-- WAI:END -->`
    blocks
  - `genesis::envelope` — shared `Envelope` for all `--json` output
  - `genesis::config` — `ProjectConfig`/`UserConfig` via `ConfigFile` trait
  - `genesis::guide` — `Guide` scaffold threaded through CLI and command
    handlers
  - `genesis::feedback` — error-scratch recording, context gathering, GitHub
    issue creation (`feedback` subcommand)
- **feedback subcommand** — `wai feedback bug|friction|docs-gap|aix-gap|idea`
  with `--dry-run`, `--from-last-error`, `--web`, `--no-context`,
  `--redact-remote` flags
- **suite plugin detection** — `wai status` now auto-detects the full
  charly-vibes toolchain:
  - `testaruda` — detected via `testaruda.toml`; surfaces metrics
  - `espectacular` — detected via `.espectacular/`; surfaces doctor output
  - `dont` — detected via `.dont/`; surfaces claim grounding status
  - `pretender` — detected via `pretender.toml`; surfaces doctor output
  - Each tool appears in `wai status` Plugins section with passthrough
    commands (`wai testaruda select`, `wai espectacular check`, etc.)
- **suite-config linter** — new `wai doctor` checks for suite consistency:
  - espectacular gate: `.espectacular/` → `ah check` in pre-commit
  - dont gate: `.dont/` → `dont check` in pre-push
  - Badge consistency: "tracked with wai" badge → WAI managed block in AGENTS.md
  - Config validation: `testaruda.toml` and `pretender.toml` presence/validity

### Changed

- **toolchain.md** — extended from 3 tools (wai + beads + openspec) to all
  8 suite tools with detection signals, ownership, and integration docs
- **suite-conventions.md** — canonical policies for Rust edition, license,
  version scheme, just recipes, shell, and defaults across the suite
- **dependency** — switched genesis dep from git-tag to crates.io
  (`genesis-vibes = "0.2"`)

### Fixed

- **crates.io packaging** — `Cargo.toml` include field set to reduce package
  size from 68 MiB to expected size

---

## [2026.7.16] - 2026-07-15

### Fixed

- **reference projection no longer overwrites user files** — `execute_reference` (used by `wai sync` for the "reference" strategy) now checks if the target file contains user-authored content before overwriting. User-authored files (those not starting with the wai auto-generated header) are preserved. Only wai-managed reference stubs are refreshed.

---

## [2026.5.3] - 2026-07-08

### Fixed

- **lefthook via delegated hooksPath** — `wai way` now detects lefthook installed through a delegated `core.hooksPath` (e.g., when beads/bd sets hooksPath) instead of falsely reporting "hooks not installed"
- **status header** — `wai status` header now correctly shows `Workspace: <name>` when no projects exist and `Project: <project-name>` after creating a project, instead of always showing the workspace name

---

## [2026.5.2] - 2026-07-07

### Added

- **mise.toml detection** — `wai way` task-runner check now recognises `mise.toml` and `.mise.toml` as valid task runners, reporting PASS with a justfile migration suggestion

---

## [2026.5.1] - 2026-05-12

### Added

- **Autonomous `tdd-ro5` workflow** — the built-in implementation pipeline now guides agents through orient → plan → red → green → refactor → RO5U review → fix → quality ledger → ship/close with stronger gates and autonomy defaults
- **Pi autonomy integration** — installable `wai-autonomy` extension package plus machine-readable pipeline status for Pi integration
- **Decision freshness design** — added `docs/feedback-loop-design.md` describing a tracer-bullet feedback loop for detecting stale wai decision artifacts as code evolves

### Changed

- **Managed agent instructions** — generated `AGENTS.md` and `.wai/AGENTS.md` now include explicit autonomous work policy and quality-ledger expectations

---

## [2026.5.0] - 2026-05-07

### Added

- **Pipeline template discoverability** — `wai pipeline --help -v` now lists built-in pipeline templates (`scientific-research`, `tdd-ro5`) and shows current pipeline commands such as `init`, `start`, `next`, `suggest`, and `gates`
- **Pipeline init help coverage** — `wai pipeline init --help -v` now surfaces the same built-in template list through compound help routing

### Changed

- **Pipeline help modernization** — refreshed stale examples and internals from legacy `create`/`run`/`advance` and `.yml` wording to current `init`/`start`/`next` and `.toml` pipeline definitions
- **Built-in template registry** — centralized built-in pipeline template names so help text and template resolution stay aligned

---

## [2026.4.8] - 2026-04-28

### Added

- **Ubiquitous language guidance** — `wai way` now checks for a `.wai/resources/ubiquitous-language/` directory and reports PASS/INFO with setup suggestions; managed block injection teaches agents to use progressive disclosure when loading terminology files
- **`ubiquitous-language` skill template** — `wai add skill <name> --template ubiquitous-language` scaffolds a maintenance workflow for keeping bounded-context terminology up to date
- **Concept page** — new documentation page explaining the ubiquitous language directory layout, progressive disclosure rationale, `wai way` detection states, and managed block injection

### Fixed

- **Compound subcommand help routing** — `wai add skill --help` now renders skill-specific help instead of falling back to the generic `add` help; `try_render_help` collects two positional tokens before resolving help content
- **Symlink projection idempotency** — `execute_symlink` no longer deletes and recreates correct symlinks on every `wai sync` call; up-to-date checks compare destinations against expected sources and skip unnecessary work
- **Beads sync guidance** — managed block and `wai close` no longer hardcode deprecated sync guidance; content is now generated dynamically from the current beads configuration

---

## [2026.4.5] - 2026-04-19

### Added

- **Prime plan context** — `wai prime` now shows recent plans even when the latest handoff is empty, so resume context still includes intended next work
- **Initialization workflow improvements** — `wai init` better repairs and refreshes existing workspaces during re-init
- **Built-in `.agents` projection** — initialization now ships built-in agent configuration projection support out of the box
- **Implementation status page check** — `wai way` now checks for a docs status page to improve implementation-status discoverability
- **Agent projection sync check** — `wai way` now reports whether projected agent config appears out of sync and points to the relevant fix path

### Changed

- **Local artifact ignores** — `.gitignore` now excludes local agent/tool artifacts such as `.claude/worktrees/` and `.codex`
- **Repo maintenance cleanup** — archived completed wai project artifacts and finished associated ticket housekeeping

---

## [2026.4.4] - 2026-04-17

### Added

#### Artifact Locking & Integrity Verification
- **SHA-256 artifact hashing** — tamper-evident hashing for pipeline artifacts with LF-normalized content (`sha2` crate)
- **`wai pipeline lock`** — lock current step's artifacts with SHA-256 hashes stored in `.lock` sidecar TOML files
- **`wai pipeline verify`** — recompute hashes and report integrity mismatches (exits non-zero on failure)
- **Auto-lock on advancement** — `wai pipeline next` automatically locks artifacts when step has `lock = true`
- **`--corrects=<path>` flag** — create addenda referencing locked artifacts via `wai add`; auto-tags with `pipeline-addendum:<step-id>`
- **Unlock warning** — warns when `--corrects` targets an unlocked artifact
- **Doctor lock checks** — `wai doctor` walks `.lock` sidecars and verifies SHA-256 integrity

#### Coverage Gate
- **CoverageGate tier** — new gate tier requiring input coverage manifests at pipeline step boundaries
- **Coverage gate blocking** — `wai pipeline next` blocks when coverage manifest is missing
- **Lock-without-gate warning** — `wai pipeline validate` warns when step locks artifacts without a gate
- **Addenda display** — `wai pipeline current` shows addenda for the active step

#### Other
- **Context threshold warning** — managed block warns the user when context nears 40% instead of silently closing

### Fixed
- **`--project` flag position** — `wai phase next --project foo` now accepted (marked as global arg)
- **Embedded dolt mode** — switched from server mode to prevent zombie `dolt sql-server` processes causing lock errors
- **Stale quick reference** — updated `pipeline run`→`pipeline start` and `pipeline advance`→`pipeline next`
- **Broken doc links** — corrected anchor refs and dead relative links across docs
- **Clippy lints** — resolved `unnecessary_sort_by`, `question_mark`, `manual_checked_ops` from Rust 1.95
- **Test assertion** — narrowed `doctor_warns_wai_project_empty` to avoid false matches on CI

### Changed
- **Documentation overhaul** — new concept pages (sessions, reasoning, toolchain synergy, glossary, architecture, adopt-wai guide), rewritten introduction with problem/solution framing
- **Comprehensive docs audit** — documented review artifacts, resource commands, safe mode, all 16 doctor checks, and 5 missing pipeline subcommands

---

## [2026.4.2] - 2026-04-07

### Fixed
- **Beads CLI discoverability** — managed block now prominently shows `bd` as the CLI command throughout (detected tools, "When to Use What" table, key distinction, quick reference header) so agents stop looking for a `beads` binary that doesn't exist

---

## [2026.4.1] - 2026-04-02

### Added

#### Pipeline Gates
- **Gate protocol engine** — 4-tier validation system (artifact, review, oracle, custom) for enforcing quality checks at pipeline step boundaries
- **`wai pipeline show`** — display pipeline definition with steps and gate requirements
- **`wai pipeline gates`** — list all gates for a pipeline with validation tier details
- **`wai pipeline check`** — check gate satisfaction status for the current run
- **`wai pipeline validate`** — run full gate validation before advancing to next step
- **Oracle system** — LLM-powered validation with workspace scaffolding and structured prompts
- **Built-in gate templates** — reusable gate definitions for common validation patterns
- **Step-level artifact tagging** — pipeline steps can declare required artifact types
- **Metadata parsing** — structured gate metadata with managed block integration
- **Pipeline doctor checks** — `wai doctor` validates pipeline gate configurations

#### Unified Project Resolution
- **`wai project use <name>`** — session-scoped project binding via `WAI_PROJECT` env var
- **`WAI_PROJECT` environment variable** — set active project without `--project` flag on every command
- **Resolution source indicator** — `wai phase show` displays how the project was resolved (flag, env, default)
- **Unified `resolve_project()`** — all commands now use consistent project resolution logic
- **Doctor checks** — `wai doctor` validates `WAI_PROJECT` configuration

#### Review Artifacts
- **Review artifact type** — `wai add review` with structured frontmatter for capturing review findings

### Fixed
- **Path traversal in reviews** — `--reviews` target now rejects path traversal attempts
- **Ro5 review findings** — addressed issues found during Rule of 5 quality pass

### Changed
- **Refactored project resolution** — migrated all commands from ad-hoc resolution to unified `resolve_project()`

---

## [2026.3.5] - 2026-03-24

### Added
- **Shell linting check in `wai way`** — detects shell scripts (`.sh`/`.bash` files in root, `scripts/`, `bin/`) and GitHub Actions workflows, then checks for `actionlint` and `shellcheck` availability. Recommends the appropriate tool based on what's present — actionlint for workflow YAML with embedded `run:` blocks, shellcheck for standalone scripts.

---

## [2026.3.4] - 2026-03-20

### Added
- **Interactive topic guides** — `wai way <topic>` prints an LLM facilitation guide that instructs an AI assistant to walk the user through setting up a specific aspect of their repository interactively, one decision at a time. 9 topics available: `ai`, `ci`, `coverage`, `devxp`, `docs`, `gh`, `hooks`, `issues`, `specs`. Each guide detects current repo state, provides a TL;DR for fast LLM orientation, and includes structured discussion topics with trade-offs and guidelines.

---

## [2026.3.3] - 2026-03-14

### Added
- **Typos and vale checks in `wai way`** — spell checking (`typos`) and prose linting (`vale`) are now included in the repo hygiene check matrix
- **Lefthook git hooks** — added `lefthook.yml` for local CI checks (format, lint)
- **LLM discoverability** — added `llms.txt` for machine-readable project context
- **LLM authorship disclaimer** — added AI attribution notice to README and docs

### Fixed
- **Test TTY hang** — set `no_input` context in unmanaged directory test to avoid blocking on TTY
- **Reflect test** — updated to use `ReflectArgs` struct
- **Formatting** — applied `cargo fmt` to resolve style drift

---

## [2026.3.2] - 2026-03-06

### Added
- **Safety check for symlink directory removal** — `wai sync` now checks if a target directory contains unmanaged data before removing it; prompts in interactive mode, fails in non-interactive
- **Plugin execution timeouts** — external plugin commands are now terminated after 30 seconds to prevent indefinite hangs

### Fixed
- **Atomic state file writes** — `state.yml` is now written via temp file + rename to prevent corruption on concurrent access
- **LLM context character budget** — `wai why` enforces a 100,000-character limit on artifact content added to prompts, truncating with a clear marker

### Changed
- **Deprecated `[why]` config section** — `[why]` in `.wai/config.toml` is deprecated in favour of `[llm]`; a warning is printed at runtime and the legacy write path has been removed
- **Refactored `search` and `reflect` commands** — internal argument structs replace bare parameter lists (fixes `too_many_arguments` Clippy warning)
- **Clippy cleanup** — resolved 22 warnings across 10 files (collapsible `if`, redundant closures, doc comment indentation)

---

## [2026.3.1] - 2026-03-05

### Added

#### Issue Linkage
- **`--bead` flag** — `wai add research/plan/design --bead <id>` links an artifact to a beads issue ID via YAML frontmatter

#### Init
- **Git auto-commit** — `wai init` automatically stages and commits `.wai/` when inside a git repo (best-effort; silent on failure)

#### Pipeline Refactor
- **`wai pipeline init <name>`** — scaffold a new TOML pipeline definition
- **`wai pipeline start <name> --topic=<slug>`** — start a run; writes run ID to `.wai/.pipeline-run` so `wai add` picks it up without `WAI_PIPELINE_RUN`
- **`wai pipeline next`** — advance to the next step in the active run
- **`wai pipeline current`** — show the current step of the active run
- **`wai pipeline suggest "<query>"`** — get a skill suggestion for a topic
- Removed deprecated `pipeline create/run/advance` commands

#### Beads Memories Integration
- `wai reflect --save-memories` — extract top-level bullets and persist each as a bd memory
- `bd memories` context surfaced in `wai status`, `wai prime`, and `wai handoff`

#### Workspace
- Plugin definitions migrated from YAML to TOML (`.wai/plugins/*.toml`)
- `valid_patterns` derived from the CLI struct — no manual maintenance required

### Fixed
- `wai close` and `wai reflect` are now idempotent
- `wai move` falls back to copy+delete on cross-device rename
- `wai add` uses `create_dir_all` before writing artifacts
- `wai way` prek hook detection handles `core.hooksPath` and tool conflicts
- Non-TTY multi-project resolve now errors cleanly
- `wai doctor` suppresses projection warnings when projections are deliberately empty
- `tool_commit` in config only updated during `wai init`, not every invocation
- Error messages no longer have whimsical prefixes
- `wai ls` adds timeout, progress indicator, and parallel call cap
- `wai reflect` handles AgentBackend sentinel correctly

### Documentation
- Pipeline section updated to reflect new `init/start/next/current/suggest` API
- `--bead` flag documented on all `wai add` subcommands

---

## [2026.2.1] - 2026-02-25

### Added

#### Pipeline Workflows
- **Pipeline Resource** — `wai pipeline create/run/advance/status/list` for ordered multi-skill workflows
- **Auto-tagging** — `wai add` commands auto-inject `pipeline-run:<id>` tag when `WAI_PIPELINE_RUN` env var is set
- Pipeline state persisted as YAML in `.wai/resources/pipelines/`

#### Skills & Resources
- **Hierarchical Skill Names** — `category/action` format (e.g. `issue/gather`) with full path support
- **Skill Templates** — `wai resource add skill --template=gather|create|tdd|rule-of-5` built-in starters
- **Global Skill Library** — `wai resource install --global` / `--from-repo` for cross-project sharing
- **Skill Export/Import** — `wai resource export` and `wai resource import archive` for tar.gz archives

#### Sync & Agent Config
- **Claude Code Projection** — `target: claude-code` built-in translates wai skills to Claude Code slash commands
- **Copy Sync Strategy** — new `copy` strategy alongside symlink/inline/reference
- **Sync Dry-run** — `wai sync --dry-run` previews changes without writing

#### Search & Artifacts
- **Tag Filtering** — `wai search --tag <tag>` filters by YAML frontmatter tags
- **Latest Filter** — `wai search --latest` returns only the most recent match
- **Tags on Plans/Designs** — `--tags` flag added to `wai add plan` and `wai add design`

#### Session Management
- **OpenSpec in Checklist** — `wai close` session-close checklist now includes openspec tasks.md step
- **Cross-tool Tracking** — managed block tracks beads + openspec state across sessions

### Fixed
- 32 test failures after way-agnostic rename and workspace changes
- Symlink sync strategy handling
- Non-TTY multi-project resolve now errors cleanly

### Documentation
- `pipeline` added to `wai --help` COMMANDS, per-command help, and `wai -vv` env vars
- `WAI_PIPELINE_RUN` documented in `wai add --help` and `wai pipeline run --help`
- `wai way` checks refactored to tool-agnostic capability names

---

## [2026.2.0] - 2026-02-20

### Added

#### Core Features
- **Tutorial Mode** - Interactive quickstart guide with `wai tutorial`
- **Doctor Command** - Comprehensive workspace health checks with auto-fix capability
- **Way Command** - Repository best practices checker with AI-friendly development recommendations
- **Resource Management** - Command structure for skills/rules/context (implementation in progress)
- **External Command Pass-through** - Direct plugin command execution (e.g., `wai beads list`)

#### Search & Discovery
- **Advanced Search** - Regex support, type filtering, project scoping, result limiting
- **Timeline Filtering** - Date range filtering with `--from` and `--to` flags
- **Timeline Ordering** - Reverse chronological order with `--reverse`

#### Agent Configuration
- **Config Edit** - Edit agent configs in `$EDITOR` with `wai config edit`
- **Sync Preview** - Check sync status with `wai sync --status` before applying
- **Three Sync Strategies** - Symlink, inline, and reference projection strategies

#### Plugin System
- **Plugin Lifecycle** - Enable/disable plugins with `wai plugin enable/disable`
- **Plugin Hooks** - Three hook types (on_status, on_handoff_generate, on_phase_transition)
- **Custom Plugins** - YAML-based plugin definitions in `.wai/plugins/`

#### Workflow Features
- **Workflow Detection** - Four pattern types with context-aware suggestions
- **Phase History** - Complete transition tracking with timestamps
- **Artifact Tags** - YAML frontmatter tagging for research artifacts
- **Safe Mode** - Read-only operation mode with `--safe` flag

#### Output & Integration
- **JSON Output** - Machine-readable output for all major commands
- **Global Flags** - `--json`, `--no-input`, `--yes`, `--safe` for automation
- **Error Recovery** - Self-healing error messages with actionable suggestions

### Enhanced
- **Status Command** - Now includes plugin context, OpenSpec integration, and suggestions
- **Handoff Generation** - Includes plugin context via hooks (git status, open issues, etc.)
- **Phase Management** - Added phase history tracking and visualization
- **Plugin Integration** - OpenSpec progress tracking in status output

### Documentation
- Complete documentation overhaul with 7 major guides
- Real-world workflow examples
- JSON output integration examples
- Troubleshooting guides
- Advanced features documentation

### Technical
- Miette-based error handling with diagnostics
- Managed block injection for AGENTS.md and CLAUDE.md
- Comprehensive doctor validation checks
- Plugin hook system architecture

## [Previous Versions]

Earlier versions focused on core PARA structure, basic artifact management, and phase tracking. See git history for details.

---

## Upgrade Guide

### From Earlier Versions

If you're upgrading from an earlier version of wai:

1. **Backup your workspace:**
   ```bash
   cp -r .wai .wai.backup
   ```

2. **Run doctor to check for issues:**
   ```bash
   wai doctor
   ```

3. **Auto-fix common issues:**
   ```bash
   wai doctor --fix
   ```

4. **Review new features:**
   ```bash
   wai tutorial  # Run interactive tutorial
   wai --help -v # View all commands
   ```

### Breaking Changes

**None in 2026.2.0** - All changes are backwards compatible.

### Deprecations

**None** - No features have been deprecated in this release.

### New Recommended Practices

1. **Use `wai doctor` regularly** - Catches sync issues and workspace problems early
2. **Leverage JSON output** - Enables powerful automation and integration
3. **Try workflow detection** - `wai status` now provides context-aware suggestions
4. **Use safe mode for exploration** - `--safe` prevents accidental modifications

---

## Future Plans

### Planned Features
- Project templates (--template flag reserved)
- Full resource management implementation
- Workflow customization in config
- Enhanced plugin discovery
- Performance optimizations

### Under Consideration
- Multi-workspace support
- Remote handoff sync
- AI-assisted artifact summarization
- Integration with more dev tools

---

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines on contributing to wai.

## License

MIT License - See [LICENSE](LICENSE) for details.
