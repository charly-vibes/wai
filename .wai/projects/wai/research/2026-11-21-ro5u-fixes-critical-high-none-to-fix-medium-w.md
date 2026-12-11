---
tags: [pipeline-run:tdd-ro5-2026-11-21-wai-4rn7-23-research-management-pilot-rebind, pipeline-step:fix-review]
---

RO5U-FIXES: Critical/high — none to fix. Medium (weak assertion in add_research_single_project_still_works_without_flag, tests/suite_sync_dry_run_does_not_create_files.rs:696) — explicitly DEFERRED with reason: this ticket's scope is declarative TOML binding only (no-fabrication rule; strengthening a pre-existing test is behavior-impacting test change deserving its own red-green cycle). Deferral tracked: follow-up wai-4rn7.23.1 filed with acceptance criteria. Low — none. Tests after fixes: no fixes applied, contracts unchanged; ah check --json still research-management=0 / run-tests passed=5 failures=0. Commands run: ah check --json (verified post-review state unchanged), bd create wai-4rn7.23.1.
