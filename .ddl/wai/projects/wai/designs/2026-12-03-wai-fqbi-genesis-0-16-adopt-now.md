---
tags: [pipeline-run:tdd-ro5-2026-12-03-wai-fqbi-genesis-0-16-adopt-now, pipeline-step:adopt-now]
---

ADOPT-NOW: genesis-vibes 0.16.0 adopted; review lane (no code this ticket). The pin bump 0.15 -> 0.16 already landed in commit b38b7b2 ("chore(deps): genesis-vibes 0.15 -> 0.16 (uncommitted_files rename-line contract, tpf 3.7 verified migrated)"); per that commit message the uncommitted_files rename-line contract change and template-pipeline-format 3.7 were verified migrated before landing.

## Evidence anchors

- `Cargo.toml:78` — `genesis-vibes = { version = "0.16", features = ["update-check"] }` (pin bumped from "0.15")
- commit `b38b7b20b5f563682584a3d0aa3070462fa47cef` — subject: "chore(deps): genesis-vibes 0.15 -> 0.16 (uncommitted_files rename-line contract, tpf 3.7 verified migrated)"
- `Cargo.lock:571-572` — `name = "genesis-vibes"` / `version = "0.16.0"` (lock entry on disk, to be committed by orchestrator with the batch)

## Dependabot coverage

`.github/dependabot.yml` already exists and covers the cargo ecosystem: `package-ecosystem: cargo`, directory `/`, weekly schedule (plus a github-actions entry). Already enabled, no action.

## Gates note

`just test` / `just ci` green-verification is run by the orchestrator after the batch — pending-verification at write time.
