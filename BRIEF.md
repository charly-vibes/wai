# Project status brief

## Purpose / current state

none

## Focus

none

## In flight

- wai-0awg — Invalidate hook approval when repository identity or script contents change (status: open; priority: 1; age: 63d)
- wai-4rn7 — Triage ah check: 426 structural spec-test findings (381 no-tests-declared, 39 no-toml, 4 orphan-toml, 2 slug-collision) (status: open; priority: 1; age: 30d)
- wai-4wp8 — Research: Hegel property-based testing plan (antithesis-research) (status: open; priority: 1; age: 25d)
- wai-fvhv — QA round: 100+ wai CLI findings across usability, docs, scope, code quality, and test coverage (status: open; priority: 1; age: 212d)
- wai-fvhv.84 — Scope: Define product boundary between workflow management and repository-hygiene auditing (status: open; priority: 1; age: 212d)
- wai-fvhv.93 — Scope: Evaluate plugin-system scope against maintenance budget (status: open; priority: 1; age: 212d)
- wai-fvhv.94 — Scope: Clarify tutorial target audience and success criteria (status: open; priority: 1; age: 212d)
- wai-g2iv — lefthook spk-lint gate calls wrong linter for openspec tree (status: open; priority: 1; age: 30d)
- wai-j333 — Adopt kaya: research record as the single source of truth (status: open; priority: 1; age: 16d)
- wai-j333.1 — Bootstrap kaya record: inventory, seed, capture recipe, kaya check green locally (status: open; priority: 1; age: 16d)
- wai-j333.5 — kaya record gates: hooks, CI parity, record-lag (status: open; priority: 1; age: 16d; blocked by: wai-j333.1)
- wai-j333.6 — kaya publication: generated dossier in docs + link check (status: open; priority: 1; age: 16d; blocked by: wai-j333.5)
- wai-j333.7 — kaya SSOT cutover: versions.ddl.toml pin + duplicate-doc retirement (status: open; priority: 1; age: 16d; blocked by: wai-j333.6)
- wai-jzhn — Implement Hegel property tests (status: open; priority: 1; age: 25d; blocked by: wai-4wp8)
- wai-vqd8 — epic: EGRP Arbiter — spawned review, evidence gate, review canaries, batch gate, autonomy levels, digest (status: open; priority: 1; age: 0d)
(120 more omitted)

## Blocked / waiting

- wai-j333.5 — kaya record gates: hooks, CI parity, record-lag (status: open; priority: 1; age: 16d; blocked by: wai-j333.1)
- wai-j333.6 — kaya publication: generated dossier in docs + link check (status: open; priority: 1; age: 16d; blocked by: wai-j333.5)
- wai-j333.7 — kaya SSOT cutover: versions.ddl.toml pin + duplicate-doc retirement (status: open; priority: 1; age: 16d; blocked by: wai-j333.6)
- wai-jzhn — Implement Hegel property tests (status: open; priority: 1; age: 25d; blocked by: wai-4wp8)
- wai-vqd8.12 — tdd-ro5: ship-close oracles (ah check + just e2e on archived OpenSpec change + level policy) behind a flag (EGRP Q1) (slice 1) (status: blocked; priority: 1; age: 0d; blocked by: wai-vqd8.10, wai-vqd8.11, wai-vqd8.13, wai-vqd8.18, wai-vqd8.20, wai-vqd8.23, wai-vqd8.4)
(20 more omitted)

## Next / ready

- wai-0awg — Invalidate hook approval when repository identity or script contents change (status: open; priority: 1; age: 63d)
- wai-4rn7 — Triage ah check: 426 structural spec-test findings (381 no-tests-declared, 39 no-toml, 4 orphan-toml, 2 slug-collision) (status: open; priority: 1; age: 30d)
- wai-4wp8 — Research: Hegel property-based testing plan (antithesis-research) (status: open; priority: 1; age: 25d)
- wai-fvhv — QA round: 100+ wai CLI findings across usability, docs, scope, code quality, and test coverage (status: open; priority: 1; age: 212d)
- wai-fvhv.84 — Scope: Define product boundary between workflow management and repository-hygiene auditing (status: open; priority: 1; age: 212d)
(104 more omitted)

## Parked

none

### Needs re-triage

none

## Recent

- 87119db7fe41689bf5f92b277a6c8976d82d063b beads: EGRP tickets — files metadata as JSON lists, issue-review source prompt, release+reinstall ticket (2026-12-11T16:04:21Z)
- 9ac406e89f42e5f1c8ec8edb5d3daebbfb9de7a1 beads: apply issue-review fixes to EGRP tickets (splits ≤120m, deps, red gates, files, base_commit, x-repo blocks) (2026-12-11T14:47:45Z)
- b568482eb61092f0aee7bfe318f875dc0c7027de beads: file EGRP v0.3 implementation tickets (epic + children, phase-ordered) (2026-12-11T14:34:36Z)
- 4afd57fa640476ab5c90b96d66d1012a3c7b4f3c fix: wai doctor bridges genesis 0.17 CheckStatus::NotApplicable — summary count, Advisory severity, dimmed dash icon (2026-12-03T22:02:19Z)
- 4d401d93229af664449844e48ace159f3a385e7b deps: genesis-vibes 0.17 (follows 5fc90b0; push blocked by ah-check corpus debt) (2026-12-03T21:43:00Z)
(195 more omitted)

## Health + confidence

Health: **amber** — basis: signals — owner: none — reason: orphan_commits: 20 commits in the 14-day window link no tracker id or open work-item path: 23db9e9bd6bce3f2926edbbee472b681c1dff20a (fix(release): pin wild-vibes 0.2.0 — the 0.2.1 pin never existed); 2ab444f0f390adcbb6f92febf63bd36c3a838646 (docs: session close — handoff + whisper routing (gate dogfood, v2026.12.1 release)); 403defe51ed30dd2e6c1541b452ead573da824bd (refactor: adopt genesis 0.15 — atomic_write for state saves, worktree_facts replaces hand-rolled rev-parse (genesis-mqt, genesis-jxg.3)); 4afd57fa640476ab5c90b96d66d1012a3c7b4f3c (fix: wai doctor bridges genesis 0.17 CheckStatus::NotApplicable — summary count, Advisory severity, dimmed dash icon); 4b591c13140260cf6489ffb5e51a7ca13e0e8041 (chore(pins): pretender 0.7.0 → 0.13.0 — completes b93939f (ci.yml updated then, pin file missed); caught by ddl's s4 fleet dogfood matrix); 4d401d93229af664449844e48ace159f3a385e7b (deps: genesis-vibes 0.17 (follows 5fc90b0; push blocked by ah-check corpus debt)); 5d0292d4dda5be97e8b6744713d104aaf9f70ccb (feat(release): attach wild contract bundle to releases (bd wild-5n8)); 8353224c9f1f6ebb53421f6be79d86cb376e8bdf (adoption: ddl 0.12.0 init --gates — armed pre-commit gates, beads-semantics block, dolt-server-config, status record + brief renders (DDL-44k)); 83c8ac1827c93e68d8db102db45fee312e021654 (fix(ci): update-notice tests under GITHUB_ACTIONS; docs tag runs build-only); 87119db7fe41689bf5f92b277a6c8976d82d063b (beads: EGRP tickets — files metadata as JSON lists, issue-review source prompt, release+reinstall ticket); 9ac406e89f42e5f1c8ec8edb5d3daebbfb9de7a1 (beads: apply issue-review fixes to EGRP tickets (splits ≤120m, deps, red gates, files, base_commit, x-repo blocks)); b1a5d51c9c21293ca2e6b9517ee79a1aeb4630c8 (tickets: ground 9 open gh issues into bd (gh#21,#32,#35,#48,#62,#64,#67,#69,#68)); b38b7b20b5f563682584a3d0aa3070462fa47cef (chore(deps): genesis-vibes 0.15 -> 0.16 (uncommitted_files rename-line contract, tpf 3.7 verified migrated)); b3f0e4916174e9aaf955f5bf1eaa4e6570d4ce65 (tickets: issue-review fixes over the gh-grounded batch (ro5)); b568482eb61092f0aee7bfe318f875dc0c7027de (beads: file EGRP v0.3 implementation tickets (epic + children, phase-ordered)); b8ab82195a357ab2ed058d1518104f32ffbfab09 (chore: drop temporary debug test module); b93939fbb2a8abd096766b911108771fa5efbce0 (chore(tooling): pin pretender 0.13.0 (local+CI), fix ctx helper under new gate); bb718ea38d5d68162e983c3f7fd1705f01683050 (tickets: close 9 gh-grounded tickets (batch fixes), file 2 follow-ups; refresh renders); dc3e86dc8a7e93a278a3ddd1b6b9be645efdbdfb (chore(gates): refresh ddl renders + pretender baseline after ticket batch); fa358ff9b6926e8e7d3cef536440564242925c50 (release: v2026.12.1); spec_change_without_bead: openspec changes link no tracker id: `add-init-new-ux` changed 8 days ago, `add-way-typescript-guide` changed 8 days ago
- signal: orphan commits — 20 commits in the 14-day window link no tracker id or open work-item path: 23db9e9bd6bce3f2926edbbee472b681c1dff20a (fix(release): pin wild-vibes 0.2.0 — the 0.2.1 pin never existed); 2ab444f0f390adcbb6f92febf63bd36c3a838646 (docs: session close — handoff + whisper routing (gate dogfood, v2026.12.1 release)); 403defe51ed30dd2e6c1541b452ead573da824bd (refactor: adopt genesis 0.15 — atomic_write for state saves, worktree_facts replaces hand-rolled rev-parse (genesis-mqt, genesis-jxg.3)); 4afd57fa640476ab5c90b96d66d1012a3c7b4f3c (fix: wai doctor bridges genesis 0.17 CheckStatus::NotApplicable — summary count, Advisory severity, dimmed dash icon); 4b591c13140260cf6489ffb5e51a7ca13e0e8041 (chore(pins): pretender 0.7.0 → 0.13.0 — completes b93939f (ci.yml updated then, pin file missed); caught by ddl's s4 fleet dogfood matrix); 4d401d93229af664449844e48ace159f3a385e7b (deps: genesis-vibes 0.17 (follows 5fc90b0; push blocked by ah-check corpus debt)); 5d0292d4dda5be97e8b6744713d104aaf9f70ccb (feat(release): attach wild contract bundle to releases (bd wild-5n8)); 8353224c9f1f6ebb53421f6be79d86cb376e8bdf (adoption: ddl 0.12.0 init --gates — armed pre-commit gates, beads-semantics block, dolt-server-config, status record + brief renders (DDL-44k)); 83c8ac1827c93e68d8db102db45fee312e021654 (fix(ci): update-notice tests under GITHUB_ACTIONS; docs tag runs build-only); 87119db7fe41689bf5f92b277a6c8976d82d063b (beads: EGRP tickets — files metadata as JSON lists, issue-review source prompt, release+reinstall ticket); 9ac406e89f42e5f1c8ec8edb5d3daebbfb9de7a1 (beads: apply issue-review fixes to EGRP tickets (splits ≤120m, deps, red gates, files, base_commit, x-repo blocks)); b1a5d51c9c21293ca2e6b9517ee79a1aeb4630c8 (tickets: ground 9 open gh issues into bd (gh#21,#32,#35,#48,#62,#64,#67,#69,#68)); b38b7b20b5f563682584a3d0aa3070462fa47cef (chore(deps): genesis-vibes 0.15 -> 0.16 (uncommitted_files rename-line contract, tpf 3.7 verified migrated)); b3f0e4916174e9aaf955f5bf1eaa4e6570d4ce65 (tickets: issue-review fixes over the gh-grounded batch (ro5)); b568482eb61092f0aee7bfe318f875dc0c7027de (beads: file EGRP v0.3 implementation tickets (epic + children, phase-ordered)); b8ab82195a357ab2ed058d1518104f32ffbfab09 (chore: drop temporary debug test module); b93939fbb2a8abd096766b911108771fa5efbce0 (chore(tooling): pin pretender 0.13.0 (local+CI), fix ctx helper under new gate); bb718ea38d5d68162e983c3f7fd1705f01683050 (tickets: close 9 gh-grounded tickets (batch fixes), file 2 follow-ups; refresh renders); dc3e86dc8a7e93a278a3ddd1b6b9be645efdbdfb (chore(gates): refresh ddl renders + pretender baseline after ticket batch); fa358ff9b6926e8e7d3cef536440564242925c50 (release: v2026.12.1)
- signal: spec change without bead — openspec changes link no tracker id: `add-init-new-ux` changed 8 days ago, `add-way-typescript-guide` changed 8 days ago

## Sources & freshness

| source | status | observed_at | staleness | detail |
| --- | --- | --- | --- | --- |
| beads | present | 2026-12-11T17:24:27Z | fresh | 23 malformed line(s) skipped in .beads/issues.jsonl |
| git | present | 2026-12-11T16:04:21Z | fresh | none |
| openspec | present | 2026-12-03T20:13:42Z | fresh | none |
| whisper | present | 2026-12-03T20:00:35Z | fresh | none |
| curation | present | 2026-11-18T21:12:08Z | stale | none |

Curation: updated_at 2026-11-18T21:12:08Z; confirmed_at none.

Freshness: generated_at 2026-12-11T17:47:09Z; per-source observed_at and staleness are listed above.
