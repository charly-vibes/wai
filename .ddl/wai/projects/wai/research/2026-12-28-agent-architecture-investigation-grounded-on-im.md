# Agent-architecture investigation, grounded on implementation (2026-12-28)

Source: Claude conversation `21953a68-7026-3ad7-b293-72a3732b8e85` ("Formal revision of simple agent architecture") + its paired artifact `a-formal-revision-of-the-agent-architecture.md`. Harvested by catitas at `data/raw/_conversations/claude/21953a68-…/`. Reviewed with the Rule-of-5 method; every implementation claim was re-checked against HEAD of the named repos on this machine.

## Claim verdicts (14 checked, 11 confirmed)

| # | Chat claim | Verdict at HEAD | Evidence |
|---|---|---|---|
| 1 | `use crate::features::b::two` (item import) passes coupling checks | CONFIRMED | resolver is exact two-candidate lookup (`pretender/pretender/src/coupling/resolve.rs:142,148,101`); item paths need `src/features/b/two.rs` to exist, else `UnresolvedEdge` (`resolve.rs:89-91`) |
| 2 | unresolved list is recorded but nothing reads it | CONFIRMED | `coupling.rs:54,148-150` populates it; `attach_coupling` (`check/scan/mod.rs:237-256`) reads only modules+cycles; zero production readers |
| 3 | bare `crate::features::b::two()` never becomes an edge | CONFIRMED | only `(use_declaration) @import` feeds imports (`languages/rust/metrics.scm:24-25`); calls captured as `@call` for ABC only |
| 4 | Python coupling refused (can't read imports) | CONFIRMED | Python grammar captures no `@import`; `coupling_policy_gap` fails closed → gate FAILURE (`check/scan/mod.rs:126-155`, `check/gate/mod.rs:59,71`) |
| 5 | no `[[boundaries]]`/may_use rule exists | CONFIRMED (absence) | grep over repo: no matches; `templates/pretender.toml.example` has no boundary table |
| 6 | cycle check exists, uses same import data | CONFIRMED | `coupling/cycles.rs:15` over `graph.outgoing` built from `resolve_imports` (`coupling.rs:109,148-149`); wired to gate (`gate/mod.rs:103`) |
| 7 | `ddl init --gates` wires close-evidence, commit citations, spec linting | CONFIRMED | `cli.rs:156-161`; `gates/lefthook.rs:61,86,93`; `commands/init/gates.rs:20` |
| 8 | ddl never owns a gate definition (anti-goal) | CONFIRMED | `gates/run.rs:21` (code comment only, not in docs/) |
| 9 | no light profile in ddl | CONFIRMED (absence) | `Init` has only `tools`/`no_install`/`gates` (`cli.rs:153-161`); open design question in wai archive doc 2026-07-30 |
| 10 | no CI setup uses a merge queue | CONFIRMED, broader | 0 of 27 workflows in 8 repos trigger on merge_group/gh-queue |
| 11 | `ah check` / `cargo test` exit 0 with nothing to run | CONFIRMED | `espectacular/src/cmd_check.rs:88,139`; live run: `cargo test` on empty lib → `ok. 0 passed`, exit 0 |
| 12 | testaruda treats unresolved files as affected | CONFIRMED | `engine.rs:64,89` (SAFE-004 over-approximation); `adapter-typescript/src/main.rs:477` |
| 13 | testaruda handles tsconfig aliases | CONFIRMED | `adapter-typescript/src/resolver.rs:5,55-58,293-311` |
| 14 | "changed core code with no tests → testaruda exit 20" | STALE (was true at chat time) | fix a6450ee (mniy fail-safe) landed 2026-12-27 19:02, ~20h after the chat: unknown coverage now force-runs → exit 10 (`engine.rs:172-177`, `commands.rs:935,942`) |

## Refuted / unreproducible chat claims

- **R1 — "ddl gates selftest has one fixture, a complexity bomb."** HEAD ships 7 gate fixtures + 6 runner canaries (`selftest/fixtures.rs:316-326`, `selftest/canaries.rs:189-191`, `runner_canaries.rs:260-263`); the fixture epic DDL-c0a9 landed 2026-12-12, two weeks *before* the chat. The chat's first-order fix ("add selftest fixtures") is already implemented upstream.
- **R2 — "49 of 438 `use crate::` lines name a file directly" in four repos.** Not reproducible: the three Rust repos in scope total 249 lines (espectacular 198, dont 38, fotos 13); direct-file count (`.rs` segment / `_rs` / `#[path]`) is **0 in every checked repo** (other Rust repos: testaruda 37, pretender 163, wai 288, espectacular 212 — no four-repo set sums to 438). The chat's conclusion survives and is understated: a file-matching boundary resolver would miss ~100% of internal imports, not ~89%.
- **R3 — "your `frontier` library."** No repo named `frontier` exists under `~/para` (depth ≤5 + crate-name grep). All frontier-dependent steps (rule 4 scoring, rule 5 bypass check, build-order step 3) are ungroundable on this machine.

## Residual confirmed holes (still open at HEAD)

1. **testaruda zero-inventory vs zero-selected indistinguishable** — both exit 20, same reason string ("no tests selected"), no `total_tests == 0` branch; the phrase "this project has no tests" appears nowhere (`commands.rs:32-68,935,969-972`).
2. **Pretender item-import gap** (claims 1–3 above) — boundary/cycle work is blocked on this.
3. **No boundary rule** (claim 5) and **no light profile** (claim 9).
4. **No merge queue anywhere** (claim 10) — rule 6's enforcement point doesn't exist yet.

## Consolidated order (single, HEAD-verified)

1. ~~Add selftest fixtures~~ — done upstream (DDL-c0a9.4/.14). Remaining: separate zero-inventory (20) from zero-selected in testaruda, and make hooks reject 20 only for true zero-inventory.
2. Fix Pretender item imports (longest real-path match) and surface `unresolved` in `CheckReport` (kill the write-only field).
3. Add the `[[boundaries]]` rule on the fixed resolver; fail on *newly* unresolved vs base branch (the artifact's own "possible set" idea), with fixtures for `include!`/`#[path]`/build-script-generated code. Python/TS adapters need a 5th fixture: PEP 420 namespace packages (the proposed `index = ["__init__"]` scheme all-reds on them).
4. Merge settings in one repo (branch protection + merge queue where plan allows; full test run at merge, no testaruda selection).
5. Locate `frontier` (not on this machine) before any prediction-scoring work; gate rule 4 on the 10-change replay.

## Review verdict (Rule of 5, iteration 2, converged)

**NEEDS_REVISION** — 0 CRITICAL / 2 HIGH / 7 MEDIUM / 5 LOW. The HIGH pair are stale factual anchors feeding the "Fix this first" ordering; both are corrected above. TypeSafe (jev-1.14.0) verified all HIGH/MEDIUM-sampled findings at sub-gate confidence (0.20–0.64 < 0.8): nothing dropped, measured FP 0%, all flagged REVIEW_REQUIRED; verifier `fabricated` on CORR-002 contradicts a deterministic quote match → filed as META, not applied.

