# Change: Improve init/new UX (project path output, --no-commit, reinit --name)

Tracked as: wai-a2s9 (grounded from GitHub issue #48). Additive and
non-breaking: existing default behaviors are unchanged.

## Why

- `wai new project` prints only the project name; agents and users then
  have to guess or re-derive the location (`.wai/projects/<name>`).
- `wai init` unconditionally runs `git add .wai/ && git commit` when a
  repo exists — scripts that manage their own commits (or run inside
  sandboxes) have no way to opt out.
- `wai init --name X` on an already-initialized workspace silently
  ignores `X`, so a rename attempt is a no-op with no feedback.

## What Changes

- `wai new project` success line includes the resolved project path
  (`Created project '<name>' at <root>/.wai/projects/<name>`).
- `wai init --no-commit` skips the unconditional
  "chore: init wai workspace" auto-commit; default behavior unchanged.
- `wai init --name X` on an already-initialized workspace persists X via
  `ProjectConfig::save` instead of ignoring the flag.

## Impact

- **Affected specs:** `cli-core` (ADDED requirements: Project Path Output,
  Init No-Commit Flag, Reinit Name Persistence)
- **Affected code:** `src/commands/new.rs`, `src/commands/init.rs`,
  `src/cli/mod.rs`, `src/commands/mod.rs`, `tests/init_test.rs`,
  `tests/new_test.rs`
