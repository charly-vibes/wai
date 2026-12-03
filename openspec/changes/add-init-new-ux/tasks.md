# Tasks: add-init-new-ux

## 1. Regression tests (red-first)

- [x] 1.1 `new_project_creates_directory_structure` (tests/new_test.rs) asserts
      the success output contains the resolved path `.wai/projects/my-app`
- [x] 1.2 `init_no_commit_skips_auto_git_commit`: temp git repo + `init
      --no-commit` → `git log` empty (no auto-commit)
- [x] 1.3 `init_default_still_auto_commits`: default init in temp git repo →
      `chore: init wai workspace` commit present
- [x] 1.4 `init_reinit_with_name_persists_new_name`: re-init `--name
      renamed-ws` → config.toml contains `renamed-ws`, old name gone

## 2. Implementation

- [x] 2.1 `new.rs`: success log includes `proj_dir.display()`
- [x] 2.2 `init.rs`: `--no-commit` threads through `run` → `init_fresh` →
      skip `try_git_commit`
- [x] 2.3 `init.rs`: `reinit_existing` persists an explicit `--name` via
      `ProjectConfig::save`
- [x] 2.4 `src/cli/mod.rs` + `src/commands/mod.rs`: `--no-commit` flag and
      dispatch

## 3. Validation

- [ ] 3.1 Orchestrator runs `just test` (init/new suites included)
- [ ] 3.2 Orchestrator runs `just ci`
- [ ] 3.3 `openspec validate add-init-new-ux --strict`
