//! Purpose: the version-matched agent guide served by `wai agents-doc`.
//!
//! Responsibilities:
//! - hold the guide text: a leading `trigger:` line, the orientation body
//!   (quick start, pipelines table, detailed-instructions pointer), and
//!   exactly one `<!-- always -->` section carrying wai's minimal
//!   per-session rules;
//! - stay static: ddl captures the guide per wai version, so the output
//!   must not depend on repository state.
//!
//! Rationale: contract from DDL-5e98.2.7 — print markdown to stdout and exit
//! 0; ddl uses the trigger line as the guide index entry and copies the
//! always section verbatim into the root agent block. Never reads or writes
//! files; pure stdout.

use miette::Result;

/// The full guide printed by `wai agents-doc`.
const GUIDE: &str = "\
trigger: when starting or resuming work in a wai-managed repository — run `wai status` first to orient yourself

# wai guide

wai tracks the *why* behind decisions — research, reasoning, and design
choices that shaped the code.

## Orientation (quick start)

1. `wai sync` — ensure agent tools are projected
2. `wai status` — see active projects, phase, and suggestions
3. `bd ready` — find available work items (beads CLI: `bd`, not `beads`)

## Pipelines

Pipeline steps may have gates that enforce artifact creation, review
coverage, and oracle checks before advancement; `wai pipeline gates <name>`
shows the details.

| Pipeline | When to Use | Start |
|----------|-------------|-------|
| epic-autonomy-tdd-ro5 | Autonomously execute one ready child issue of epic wai-fvhv without routine confirmation | `wai pipeline start epic-autonomy-tdd-ro5 --topic=<topic>` |
| epic-orchestrator | Execute one ready child issue of an epic via subagent orchestration | `wai pipeline start epic-orchestrator --topic=<topic>` |
| scientific-research | Frontier-level research requiring systematic validation | `wai pipeline start scientific-research --topic=<topic>` |
| tdd-ro5 | Autonomous feature, bugfix, or refactor work where tests and review must gate progress | `wai pipeline start tdd-ro5 --topic=<topic>` |

> **Before any edit**: run `wai pipeline current --json`; if a run is active
> for this project, resume it (`wai pipeline next`) rather than starting
> ad-hoc work.

## Detailed instructions

Full workflow reference — session lifecycle, capturing work, command cheat
sheets, cross-tool sync, and PARA structure — lives in `.wai/AGENTS.md`.
Read it at the start of your first session or when you need detailed guidance.
";

/// The always section: the minimal per-session rules, copied verbatim by
/// `ddl agents sync` into the root agent block. Keep every line applicable
/// to EVERY session.
const GUIDE_ALWAYS: &str = "\
<!-- always -->
- Run `wai sync` then `wai status` at session start to orient yourself.
- Apply TDD and Tidy First throughout — failing test, then pass, then tidy.
- Run `wai search \"<topic>\"` before writing new content.
- Near ~40% context: stop and recommend `wai close` then `/clear`.
- Before any edit: `wai pipeline current --json`; resume an active run instead of ad-hoc work.
<!-- /always -->
";

/// Print the wai agent guide to stdout and exit successfully.
///
/// Pure stdout: no file reads or writes, no repository-state dependence.
pub fn run() -> Result<()> {
    print!("{GUIDE}{GUIDE_ALWAYS}");
    Ok(())
}
