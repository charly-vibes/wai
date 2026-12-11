---
tags: [pipeline-run:tdd-ro5-2026-12-01-wai-2how-editor-tester-procedural-gate-on-green-refactor-steps, pipeline-step:fix-review]
---

RO5U-FIXES: fixed during review: (1) distinct_tester_failures now uses crate::config::wai_dir(project_root) instead of hardcoded .wai path — path consistency with spawn.rs; (2) removed unused pg parameter after the refactor extracted the caller-side requires_distinct_tester() guard. Low findings tracked, not fixed: corrupt-checkpoint silent skip (defensive, consistent), positional test helper, stale installed binary (operational). Verified: command='cargo test --bin wai pipeline::' → 91 passed 0 failed.
