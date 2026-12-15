---
tags: [pipeline-run:tdd-ro5-2026-11-21-wai-4rn7-23-research-management-pilot-rebind, pipeline-step:plan]
---

PLAN wai-4rn7.23 (research-management pilot rebind): Bind contract TOMLs to REAL tests under ah 0.12.3.

Test cases to write: NONE — all 4 scenarios already have real coverage (binding-only ticket; no new tests, no fabricated bindings).

Edits (4 files, .espectacular/research-management/*.toml — append [[tests.cargo]] blocks):
1. add-research-to-current-project.toml → flags='add_research_single_project_still_works_without_flag' (scenario: wai add research <content> without --project lands in current project research/)
2. add-research-to-specific-project.toml → flags='add_research_explicit_project_works_with_multiple' (scenario: --project <name> lands in named project's research/, not others)
3. add-research-from-file.toml → flags='add_research_file_input_with_explicit_project_and_tags' (scenario: --file <path> copies content with date prefix)
4. research-with-frontmatter.toml → flags='add_research_with_tags_includes_frontmatter' + second entry flags='bead_field_written_to_frontmatter' (scenario: --tags → YAML frontmatter; optional bead field)

Narrow test command: cargo test add_research
Full verification command: ah check --json (expect 0 findings for spec research-management) + ah check --run-tests (bound tests pass) + just test
Files likely touched: .espectacular/research-management/{add-research-to-current-project,add-research-to-specific-project,add-research-from-file,research-with-frontmatter}.toml ONLY.

RED state (already true, documented): ah check emits 4 no-tests-declared for research-management. GREEN: re-run ah check → spec at 0; oracle tests-pass via bound cargo tests. Refactor: none expected (TOML-only, no code). Anti-goal: no new test fabrication; no src/ changes; no spec.md edits.
