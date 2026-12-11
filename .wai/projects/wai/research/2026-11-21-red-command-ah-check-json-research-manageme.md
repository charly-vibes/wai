---
tags: [pipeline-run:tdd-ro5-2026-11-21-wai-4rn7-23-research-management-pilot-rebind, pipeline-step:red]
---

RED: command='ah check --json' → research-management has 4 no-tests-declared findings (add-research-to-current-project, add-research-to-specific-project, add-research-from-file, research-with-frontmatter) — contracts exist but declare zero tests. Expected failure = missing [[tests.cargo]] declarations, not setup breakage. Corroborating: cargo test add_research passes (4/4 real tests exist and green) — so the gap is purely declarative binding, exactly the RED this ticket targets.
