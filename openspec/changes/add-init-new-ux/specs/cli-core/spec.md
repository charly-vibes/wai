## ADDED Requirements

### Requirement: Project Path Output

`wai new project` MUST include the resolved project directory path in its
success output, in addition to the project name.

#### Scenario: Success output names the created path

- **WHEN** `wai new project my-app` succeeds in an initialized workspace
- **THEN** the output includes the path `<root>/.wai/projects/my-app`

### Requirement: Init No-Commit Flag

`wai init --no-commit` MUST skip the automatic
"chore: init wai workspace" git commit even when the directory is inside
a git repository. Without the flag, the existing auto-commit behavior is
unchanged.

#### Scenario: No-commit leaves the repo without an init commit

- **WHEN** `wai init --no-commit` runs in an empty git repository
- **THEN** init succeeds
- **AND** the repository has no commits afterward

#### Scenario: Default init still commits

- **WHEN** `wai init` runs without `--no-commit` in an empty git repository
- **THEN** the repository contains the "chore: init wai workspace" commit

### Requirement: Reinit Name Persistence

`wai init --name X` on an already-initialized workspace MUST persist X as
the workspace name in `.wai/config.toml` instead of ignoring the flag.

#### Scenario: Re-init renames the workspace

- **WHEN** a workspace was initialized as `old-ws`
- **AND** `wai init --name renamed-ws` runs in the same directory
- **THEN** `.wai/config.toml` records `renamed-ws`
- **AND** the old name no longer appears in the config
