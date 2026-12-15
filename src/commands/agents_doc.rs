//! Purpose: the version-matched agent guide served by `wai agents-doc`.
//!
//! Responsibilities:
//! - hold the guide text: a leading `trigger:` line, the orientation body,
//!   and exactly one `<!-- always -->` section carrying wai's stop-and-ask
//!   and push-authorization rules;
//! - stay static: ddl captures the guide per wai version, so it must not
//!   depend on repository state.

use miette::Result;

/// The full guide printed by `wai agents-doc` (DDL-5e98.2.7).
///
/// Contract: markdown on stdout, exit 0, one leading `trigger:` line that
/// becomes ddl's guide index entry, and exactly one `<!-- always -->` …
/// `<!-- /always -->` section that ddl copies verbatim into the root agent
/// block. Keep the always rules in sync with the Autonomous Work Policy in
/// the managed block (`managed_block::slim_autonomous_policy`).
const GUIDE: &str = "\
trigger: when starting or resuming work in a repository that uses wai — run `wai status` first to orient yourself

# wai guide

wai tracks the *why* behind decisions — research, reasoning, and design
choices that shaped the code.

## Orientation

1. `wai sync` — ensure agent tools are projected
2. `wai status` — see active projects, phase, and suggestions
3. `bd ready` — find available work items (beads CLI: `bd`, not `beads`)

When context reaches ~40%: stop and tell the user — responses degrade past
this point. Recommend `wai close` then `/clear` to resume cleanly. Do NOT
skip `wai close` — it enables resume detection.

Before research or ticket creation: run `wai search \"<topic>\"` to check for
existing patterns before writing new content.

Full workflow reference — session lifecycle, capturing work, command cheat
sheets, cross-tool sync, and PARA structure — lives in `.wai/AGENTS.md`.

<!-- always -->
## Autonomous Work Policy

Proceed without routine confirmation when the next step is clear.
Do not ask to continue, fix, or commit — just do it.

**Stop and ask** only when:
- Conflicting requirements or ambiguous intent
- Destructive actions (data loss, force-push, drop table)
- Credentials, secrets, or external services not yet authorized
- Unresolved test failures after two attempts
- Push, deploy, or release — always get explicit authorization
- Context approaching 40% — recommend `wai close` then `/clear`
<!-- /always -->
";

/// Print the wai agent guide to stdout and exit successfully.
pub fn run() -> Result<()> {
    print!("{GUIDE}");
    Ok(())
}
