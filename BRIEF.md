# Project status brief

## Purpose / current state

none

## Focus

none

## In flight

- wai-0awg — Invalidate hook approval when repository identity or script contents change (status: open; priority: 1; age: 53d)
- wai-4rn7 — Triage ah check: 426 structural spec-test findings (381 no-tests-declared, 39 no-toml, 4 orphan-toml, 2 slug-collision) (status: open; priority: 1; age: 20d)
- wai-4wp8 — Research: Hegel property-based testing plan (antithesis-research) (status: open; priority: 1; age: 15d)
- wai-fvhv — QA round: 100+ wai CLI findings across usability, docs, scope, code quality, and test coverage (status: open; priority: 1; age: 202d)
- wai-fvhv.84 — Scope: Define product boundary between workflow management and repository-hygiene auditing (status: open; priority: 1; age: 202d)
- wai-fvhv.93 — Scope: Evaluate plugin-system scope against maintenance budget (status: open; priority: 1; age: 202d)
- wai-fvhv.94 — Scope: Clarify tutorial target audience and success criteria (status: open; priority: 1; age: 202d)
- wai-g2iv — lefthook spk-lint gate calls wrong linter for openspec tree (status: open; priority: 1; age: 20d)
- wai-j333 — Adopt kaya: research record as the single source of truth (status: open; priority: 1; age: 6d)
- wai-j333.1 — Bootstrap kaya record: inventory, seed, capture recipe, kaya check green locally (status: open; priority: 1; age: 6d)
- wai-j333.5 — kaya record gates: hooks, CI parity, record-lag (status: open; priority: 1; age: 6d; blocked by: wai-j333.1)
- wai-j333.6 — kaya publication: generated dossier in docs + link check (status: open; priority: 1; age: 6d; blocked by: wai-j333.5)
- wai-j333.7 — kaya SSOT cutover: versions.ddl.toml pin + duplicate-doc retirement (status: open; priority: 1; age: 6d; blocked by: wai-j333.6)
- wai-jzhn — Implement Hegel property tests (status: open; priority: 1; age: 15d; blocked by: wai-4wp8)
- wai-y3p7 — docs: apply README front-door standard v0.4 (§5.1) (status: open; priority: 1; age: 15d)
(88 more omitted)

## Blocked / waiting

- wai-j333.5 — kaya record gates: hooks, CI parity, record-lag (status: open; priority: 1; age: 6d; blocked by: wai-j333.1)
- wai-j333.6 — kaya publication: generated dossier in docs + link check (status: open; priority: 1; age: 6d; blocked by: wai-j333.5)
- wai-j333.7 — kaya SSOT cutover: versions.ddl.toml pin + duplicate-doc retirement (status: open; priority: 1; age: 6d; blocked by: wai-j333.6)
- wai-jzhn — Implement Hegel property tests (status: open; priority: 1; age: 15d; blocked by: wai-4wp8)
- wai-fvhv.110 — Docs: strengthen guidance for `wai plugin` management and passthrough behavior (status: open; priority: 3; age: 202d; blocked by: wai-fvhv.76, wai-fvhv.93)
(2 more omitted)

## Next / ready

- wai-0awg — Invalidate hook approval when repository identity or script contents change (status: open; priority: 1; age: 53d)
- wai-4rn7 — Triage ah check: 426 structural spec-test findings (381 no-tests-declared, 39 no-toml, 4 orphan-toml, 2 slug-collision) (status: open; priority: 1; age: 20d)
- wai-4wp8 — Research: Hegel property-based testing plan (antithesis-research) (status: open; priority: 1; age: 15d)
- wai-fvhv — QA round: 100+ wai CLI findings across usability, docs, scope, code quality, and test coverage (status: open; priority: 1; age: 202d)
- wai-fvhv.84 — Scope: Define product boundary between workflow management and repository-hygiene auditing (status: open; priority: 1; age: 202d)
(91 more omitted)

## Parked

none

### Needs re-triage

none

## Recent

- 2ab444f0f390adcbb6f92febf63bd36c3a838646 docs: session close — handoff + whisper routing (gate dogfood, v2026.12.1 release) (2026-12-01T18:50:56Z)
- 4b591c13140260cf6489ffb5e51a7ca13e0e8041 chore(pins): pretender 0.7.0 → 0.13.0 — completes b93939f (ci.yml updated then, pin file missed); caught by ddl's s4 fleet dogfood matrix (2026-12-01T18:50:00Z)
- 23db9e9bd6bce3f2926edbbee472b681c1dff20a fix(release): pin wild-vibes 0.2.0 — the 0.2.1 pin never existed (2026-12-01T17:46:00Z)
- 83c8ac1827c93e68d8db102db45fee312e021654 fix(ci): update-notice tests under GITHUB_ACTIONS; docs tag runs build-only (2026-12-01T17:37:21Z)
- fa358ff9b6926e8e7d3cef536440564242925c50 release: v2026.12.1 (2026-12-01T17:30:30Z)
(195 more omitted)

## Health + confidence

Health: **amber** — basis: signals — owner: none — reason: orphan_commits: 22 commits in the 14-day window link no tracker id or open work-item path: 01b44d833622a923674404235932be4fa7663b7a (release: 2026.11.17 — layout-aware openspec pointer; green pre-commit); 05129c03e1ad08b9dd4d5328bf55ff1adddf05c0 (pipeline: tdd-ro5 sunset-mcw run complete — ship-close approved, oracles green, wai close done); 0a62c2cf11eca8aae392942e68e8e261a075b300 (feat(way): testing topic — recommend Hegel, Bombadil, Kani stack); 21b4e0b4b2ef7d1d6a0bf3b65482f97619dad37d (spec: make the corpus valid under openspec 2.1.0); 23db9e9bd6bce3f2926edbbee472b681c1dff20a (fix(release): pin wild-vibes 0.2.0 — the 0.2.1 pin never existed); 2ab444f0f390adcbb6f92febf63bd36c3a838646 (docs: session close — handoff + whisper routing (gate dogfood, v2026.12.1 release)); 319fc8d8411acd77ae42c52fa6ab0030b598d65e (feat(doctor): tdd-ro5-gate check — flag pipeline-opted repos missing the omp TTSR gate rule); 403defe51ed30dd2e6c1541b452ead573da824bd (refactor: adopt genesis 0.15 — atomic_write for state saves, worktree_facts replaces hand-rolled rev-parse (genesis-mqt, genesis-jxg.3)); 4b591c13140260cf6489ffb5e51a7ca13e0e8041 (chore(pins): pretender 0.7.0 → 0.13.0 — completes b93939f (ci.yml updated then, pin file missed); caught by ddl's s4 fleet dogfood matrix); 5a9a1358350df5ba392158066fba7315c5192321 (fix(pipeline): terminate the bail macro so the newer-stable lint passes); 5d0292d4dda5be97e8b6744713d104aaf9f70ccb (feat(release): attach wild contract bundle to releases (bd wild-5n8)); 632aab2da537a86a95f5f735a73dc3e644c93cb8 (chore(skills): retire the pre-2.1 openspec workflows); 83c8ac1827c93e68d8db102db45fee312e021654 (fix(ci): update-notice tests under GITHUB_ACTIONS; docs tag runs build-only); 936512c7898aea0f5908bdf7b665524bd9975c1a (chore(openspec): migrate project.md into config.yaml; pin 2.1.0); 9936d42a74b3d213ef56b8d8aeb80b8d7edda578 (fix(pipeline): enforce oracle timeouts; evaluate approval before oracles); 9a29756b1391a1f46e8b068978c918d0444c8b13 (chore: dogfood podras — managed block, curation scaffold, committed brief); 9a81311a3dd3c04e04a4eaf7443f1d2282244359 (Merge pull request #63 from charly-vibes/way-testing-guide); 9c4422b054a08f53ceb8d637e464d4e828178934 (chore(openspec): adopt the 2.1 artifact layout); 9d95cd5e761feeed887f538e20f0c9c4fb2a9416 (chore(gates): render the managed gate blocks from .ddl/config.toml); b8ab82195a357ab2ed058d1518104f32ffbfab09 (chore: drop temporary debug test module); b93939fbb2a8abd096766b911108771fa5efbce0 (chore(tooling): pin pretender 0.13.0 (local+CI), fix ctx helper under new gate); fa358ff9b6926e8e7d3cef536440564242925c50 (release: v2026.12.1); spec_change_without_bead: openspec changes link no tracker id: `add-cross-tool-trace-ingestion` changed 13 days ago, `add-plugin-trust-model` changed 13 days ago, `adopt-genesis` changed 13 days ago, `fix-gate-approval-first-and-oracle-timeout` changed 6 days ago
- signal: orphan commits — 22 commits in the 14-day window link no tracker id or open work-item path: 01b44d833622a923674404235932be4fa7663b7a (release: 2026.11.17 — layout-aware openspec pointer; green pre-commit); 05129c03e1ad08b9dd4d5328bf55ff1adddf05c0 (pipeline: tdd-ro5 sunset-mcw run complete — ship-close approved, oracles green, wai close done); 0a62c2cf11eca8aae392942e68e8e261a075b300 (feat(way): testing topic — recommend Hegel, Bombadil, Kani stack); 21b4e0b4b2ef7d1d6a0bf3b65482f97619dad37d (spec: make the corpus valid under openspec 2.1.0); 23db9e9bd6bce3f2926edbbee472b681c1dff20a (fix(release): pin wild-vibes 0.2.0 — the 0.2.1 pin never existed); 2ab444f0f390adcbb6f92febf63bd36c3a838646 (docs: session close — handoff + whisper routing (gate dogfood, v2026.12.1 release)); 319fc8d8411acd77ae42c52fa6ab0030b598d65e (feat(doctor): tdd-ro5-gate check — flag pipeline-opted repos missing the omp TTSR gate rule); 403defe51ed30dd2e6c1541b452ead573da824bd (refactor: adopt genesis 0.15 — atomic_write for state saves, worktree_facts replaces hand-rolled rev-parse (genesis-mqt, genesis-jxg.3)); 4b591c13140260cf6489ffb5e51a7ca13e0e8041 (chore(pins): pretender 0.7.0 → 0.13.0 — completes b93939f (ci.yml updated then, pin file missed); caught by ddl's s4 fleet dogfood matrix); 5a9a1358350df5ba392158066fba7315c5192321 (fix(pipeline): terminate the bail macro so the newer-stable lint passes); 5d0292d4dda5be97e8b6744713d104aaf9f70ccb (feat(release): attach wild contract bundle to releases (bd wild-5n8)); 632aab2da537a86a95f5f735a73dc3e644c93cb8 (chore(skills): retire the pre-2.1 openspec workflows); 83c8ac1827c93e68d8db102db45fee312e021654 (fix(ci): update-notice tests under GITHUB_ACTIONS; docs tag runs build-only); 936512c7898aea0f5908bdf7b665524bd9975c1a (chore(openspec): migrate project.md into config.yaml; pin 2.1.0); 9936d42a74b3d213ef56b8d8aeb80b8d7edda578 (fix(pipeline): enforce oracle timeouts; evaluate approval before oracles); 9a29756b1391a1f46e8b068978c918d0444c8b13 (chore: dogfood podras — managed block, curation scaffold, committed brief); 9a81311a3dd3c04e04a4eaf7443f1d2282244359 (Merge pull request #63 from charly-vibes/way-testing-guide); 9c4422b054a08f53ceb8d637e464d4e828178934 (chore(openspec): adopt the 2.1 artifact layout); 9d95cd5e761feeed887f538e20f0c9c4fb2a9416 (chore(gates): render the managed gate blocks from .ddl/config.toml); b8ab82195a357ab2ed058d1518104f32ffbfab09 (chore: drop temporary debug test module); b93939fbb2a8abd096766b911108771fa5efbce0 (chore(tooling): pin pretender 0.13.0 (local+CI), fix ctx helper under new gate); fa358ff9b6926e8e7d3cef536440564242925c50 (release: v2026.12.1)
- signal: spec change without bead — openspec changes link no tracker id: `add-cross-tool-trace-ingestion` changed 13 days ago, `add-plugin-trust-model` changed 13 days ago, `adopt-genesis` changed 13 days ago, `fix-gate-approval-first-and-oracle-timeout` changed 6 days ago

## Sources & freshness

| source | status | observed_at | staleness | detail |
| --- | --- | --- | --- | --- |
| beads | present | 2026-12-01T17:37:22Z | fresh | 23 malformed line(s) skipped in .beads/issues.jsonl |
| git | present | 2026-12-01T18:50:56Z | fresh | none |
| openspec | present | 2026-11-25T15:19:44Z | fresh | none |
| whisper | present | 2026-12-01T18:50:14Z | fresh | none |
| curation | present | 2026-11-18T21:12:08Z | fresh | none |

Curation: updated_at 2026-11-18T21:12:08Z; confirmed_at none.

Freshness: generated_at 2026-12-01T22:03:48Z; per-source observed_at and staleness are listed above.
