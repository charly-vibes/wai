# Project status brief

## Purpose / current state

none

## Focus

none

## In flight

- wai-0awg — Invalidate hook approval when repository identity or script contents change (status: open; priority: 1; age: 64d)
- wai-4rn7 — Triage ah check: 426 structural spec-test findings (381 no-tests-declared, 39 no-toml, 4 orphan-toml, 2 slug-collision) (status: open; priority: 1; age: 31d)
- wai-4wp8 — Research: Hegel property-based testing plan (antithesis-research) (status: open; priority: 1; age: 26d)
- wai-fvhv — QA round: 100+ wai CLI findings across usability, docs, scope, code quality, and test coverage (status: open; priority: 1; age: 213d)
- wai-fvhv.84 — Scope: Define product boundary between workflow management and repository-hygiene auditing (status: open; priority: 1; age: 213d)
- wai-fvhv.93 — Scope: Evaluate plugin-system scope against maintenance budget (status: open; priority: 1; age: 213d)
- wai-fvhv.94 — Scope: Clarify tutorial target audience and success criteria (status: open; priority: 1; age: 213d)
- wai-g2iv — lefthook spk-lint gate calls wrong linter for openspec tree (status: open; priority: 1; age: 31d)
- wai-j333 — Adopt kaya: research record as the single source of truth (status: open; priority: 1; age: 17d)
- wai-j333.1 — Bootstrap kaya record: inventory, seed, capture recipe, kaya check green locally (status: open; priority: 1; age: 17d)
- wai-j333.5 — kaya record gates: hooks, CI parity, record-lag (status: open; priority: 1; age: 17d; blocked by: wai-j333.1)
- wai-j333.6 — kaya publication: generated dossier in docs + link check (status: open; priority: 1; age: 17d; blocked by: wai-j333.5)
- wai-j333.7 — kaya SSOT cutover: versions.ddl.toml pin + duplicate-doc retirement (status: open; priority: 1; age: 17d; blocked by: wai-j333.6)
- wai-jzhn — Implement Hegel property tests (status: open; priority: 1; age: 26d; blocked by: wai-4wp8)
- wai-vqd8 — epic: EGRP Arbiter — spawned review, evidence gate, review canaries, batch gate, autonomy levels, digest (status: open; priority: 1; age: 1d)
(101 more omitted)

## Blocked / waiting

- wai-j333.5 — kaya record gates: hooks, CI parity, record-lag (status: open; priority: 1; age: 17d; blocked by: wai-j333.1)
- wai-j333.6 — kaya publication: generated dossier in docs + link check (status: open; priority: 1; age: 17d; blocked by: wai-j333.5)
- wai-j333.7 — kaya SSOT cutover: versions.ddl.toml pin + duplicate-doc retirement (status: open; priority: 1; age: 17d; blocked by: wai-j333.6)
- wai-jzhn — Implement Hegel property tests (status: open; priority: 1; age: 26d; blocked by: wai-4wp8)
- wai-vqd8.21 — HITL: go/no-go to enable Arbiter ship-close by default (remove per-run human approval) (EGRP Q1) (status: open; priority: 1; age: 1d; blocked by: wai-vqd8.12)
(3 more omitted)

## Next / ready

- wai-0awg — Invalidate hook approval when repository identity or script contents change (status: open; priority: 1; age: 64d)
- wai-4rn7 — Triage ah check: 426 structural spec-test findings (381 no-tests-declared, 39 no-toml, 4 orphan-toml, 2 slug-collision) (status: open; priority: 1; age: 31d)
- wai-4wp8 — Research: Hegel property-based testing plan (antithesis-research) (status: open; priority: 1; age: 26d)
- wai-fvhv — QA round: 100+ wai CLI findings across usability, docs, scope, code quality, and test coverage (status: open; priority: 1; age: 213d)
- wai-fvhv.84 — Scope: Define product boundary between workflow management and repository-hygiene auditing (status: open; priority: 1; age: 213d)
(100 more omitted)

## Parked

none

### Needs re-triage

none

## Recent

- 532c7cb6ed5cc027bc0c45d8041b61da5f07ecfe release: prep v2026.12.2 — changelog, version bump, docs for new CLI (2026-12-12T00:43:52Z)
- b7dafd34db55b1963cfe9122817ece01ae8db356 egrp: audit verdict CLI files bugs with human provenance (wai-vqd8.20) (2026-12-12T00:35:15Z)
- 3c0a5189e5baff20e306725568658d56b8e3a9f0 egrp(p7): claim-gate fixtures for epic-orchestrator walk suites (2026-12-12T00:19:49Z)
- 3027f5fc9b932ed7997168cf68667a879bf9f745 egrp(p6): autonomy levels + breaker, audit sampler, escalation filing (2026-12-12T00:05:03Z)
- 7fb809dbeab81f6f432f8c1cd2307a6da14a2903 egrp(p5): metrics module sources (store/escapes/recall/meta) (2026-12-11T23:24:35Z)
(195 more omitted)

## Health + confidence

Health: **amber** — basis: signals — owner: none — reason: orphan_commits: 35 commits in the 14-day window link no tracker id or open work-item path: 23db9e9bd6bce3f2926edbbee472b681c1dff20a (fix(release): pin wild-vibes 0.2.0 — the 0.2.1 pin never existed); 2ab444f0f390adcbb6f92febf63bd36c3a838646 (docs: session close — handoff + whisper routing (gate dogfood, v2026.12.1 release)); 2f01f85f73ffd138f4ec999a89803ca15433435d (egrp(p4a): E2 falsifier run by wai + E3 agreement in evidence gate; hash-protected falsifiers); 3027f5fc9b932ed7997168cf68667a879bf9f745 (egrp(p6): autonomy levels + breaker, audit sampler, escalation filing); 33fc96ba143233c0caef315d4bed404765150e29 (egrp(p2): findings+E1 gate, skip ledger, batch-review claim gate, spawned review lane, verify step); 3c0a5189e5baff20e306725568658d56b8e3a9f0 (egrp(p7): claim-gate fixtures for epic-orchestrator walk suites); 3ced12dfd05a3578d0a340e528120ed5cb785807 (egrp(p5): metrics store (escape/recall/META) + Pass-0 claim recheck); 4870a315842250f7cccd796ee73308b4f6541a30 (egrp(p3b): TypeSafe severity client + DEGRADED run flag; G6 review lanes in other pipelines); 48e6e356a6bfb0a5c68ce3aaaba1ff206fa77af5 (egrp(p3a): high-risk second reviewer, overlap/E3, review canary, levels design); 4afd57fa640476ab5c90b96d66d1012a3c7b4f3c (fix: wai doctor bridges genesis 0.17 CheckStatus::NotApplicable — summary count, Advisory severity, dimmed dash icon); 4b591c13140260cf6489ffb5e51a7ca13e0e8041 (chore(pins): pretender 0.7.0 → 0.13.0 — completes b93939f (ci.yml updated then, pin file missed); caught by ddl's s4 fleet dogfood matrix); 4d401d93229af664449844e48ace159f3a385e7b (deps: genesis-vibes 0.17 (follows 5fc90b0; push blocked by ah-check corpus debt)); 4d46260532228c4eba4296d17273ae9b88a4cb9e (chore(gates): refresh ddl renders + pretender baseline after ticket batch + skill sync); 511c31eeca18879b9b11291520c8ed246d28ffb6 (chore(specs): bind cargo tests to research-management specs; track decision-matrix + orchestration-integrity; genesis tools.toml regeneration); 532c7cb6ed5cc027bc0c45d8041b61da5f07ecfe (release: prep v2026.12.2 — changelog, version bump, docs for new CLI); 7fb809dbeab81f6f432f8c1cd2307a6da14a2903 (egrp(p5): metrics module sources (store/escapes/recall/meta)); 8353224c9f1f6ebb53421f6be79d86cb376e8bdf (adoption: ddl 0.12.0 init --gates — armed pre-commit gates, beads-semantics block, dolt-server-config, status record + brief renders (DDL-44k)); 83c8ac1827c93e68d8db102db45fee312e021654 (fix(ci): update-notice tests under GITHUB_ACTIONS; docs tag runs build-only); 87119db7fe41689bf5f92b277a6c8976d82d063b (beads: EGRP tickets — files metadata as JSON lists, issue-review source prompt, release+reinstall ticket); 95efe5ac7438db3186693639168c04e99576883a (chore(deps): commit genesis-vibes 0.17 lock entry (completes 4d401d9)); 9ac406e89f42e5f1c8ec8edb5d3daebbfb9de7a1 (beads: apply issue-review fixes to EGRP tickets (splits ≤120m, deps, red gates, files, base_commit, x-repo blocks)); 9c4c28cb7b30cdce1fb8d5c01d78eff83bc415c4 (chore(skills): sync incitaciones 0.16.0 — session skill consolidation (close/next/renew/handoff → session)); a0bca97e2ff687e47a8cfbf4492f717d277d9241 (egrp(p1): non-vacuous review gate, spawn --model provenance, metrics+ship-gate designs); a902a284881a0dcbacb34341b970e277f2c741e2 (egrp(p1): review-gate modules + spawn tie wiring (completes a0bca97e)); b1a5d51c9c21293ca2e6b9517ee79a1aeb4630c8 (tickets: ground 9 open gh issues into bd (gh#21,#32,#35,#48,#62,#64,#67,#69,#68)); b38b7b20b5f563682584a3d0aa3070462fa47cef (chore(deps): genesis-vibes 0.15 -> 0.16 (uncommitted_files rename-line contract, tpf 3.7 verified migrated)); b3f0e4916174e9aaf955f5bf1eaa4e6570d4ce65 (tickets: issue-review fixes over the gh-grounded batch (ro5)); b568482eb61092f0aee7bfe318f875dc0c7027de (beads: file EGRP v0.3 implementation tickets (epic + children, phase-ordered)); b7d7ff8c803a7a576d687a9cc392feb4f347e14d (chore(wai): project artifacts — runs, research, reviews, designs, plans, handoffs, pipeline-runs (2026-11-21..12-03)); b93939fbb2a8abd096766b911108771fa5efbce0 (chore(tooling): pin pretender 0.13.0 (local+CI), fix ctx helper under new gate); bb718ea38d5d68162e983c3f7fd1705f01683050 (tickets: close 9 gh-grounded tickets (batch fixes), file 2 follow-ups; refresh renders); be59fdcf095451a968f2bca7d8a8d58f873ad71a (chore: track dont-drift config + seed; ignore dont data and lefthook stubs (.my-hooks)); dc3e86dc8a7e93a278a3ddd1b6b9be645efdbdfb (chore(gates): refresh ddl renders + pretender baseline after ticket batch); f73e858d01c3597fb6f1c66ac706666963a8c456 (chore(whisper): snap — 12-03 session records (gh-ticket grounding, supersession pair)); fa358ff9b6926e8e7d3cef536440564242925c50 (release: v2026.12.1); spec_change_without_bead: openspec changes link no tracker id: `add-arbiter-metrics-store` changed 1 days ago, `add-autonomy-levels` changed 1 days ago, `add-feature-ship-gate` changed 1 days ago, `add-init-new-ux` changed 9 days ago, `add-way-typescript-guide` changed 9 days ago
- signal: orphan commits — 35 commits in the 14-day window link no tracker id or open work-item path: 23db9e9bd6bce3f2926edbbee472b681c1dff20a (fix(release): pin wild-vibes 0.2.0 — the 0.2.1 pin never existed); 2ab444f0f390adcbb6f92febf63bd36c3a838646 (docs: session close — handoff + whisper routing (gate dogfood, v2026.12.1 release)); 2f01f85f73ffd138f4ec999a89803ca15433435d (egrp(p4a): E2 falsifier run by wai + E3 agreement in evidence gate; hash-protected falsifiers); 3027f5fc9b932ed7997168cf68667a879bf9f745 (egrp(p6): autonomy levels + breaker, audit sampler, escalation filing); 33fc96ba143233c0caef315d4bed404765150e29 (egrp(p2): findings+E1 gate, skip ledger, batch-review claim gate, spawned review lane, verify step); 3c0a5189e5baff20e306725568658d56b8e3a9f0 (egrp(p7): claim-gate fixtures for epic-orchestrator walk suites); 3ced12dfd05a3578d0a340e528120ed5cb785807 (egrp(p5): metrics store (escape/recall/META) + Pass-0 claim recheck); 4870a315842250f7cccd796ee73308b4f6541a30 (egrp(p3b): TypeSafe severity client + DEGRADED run flag; G6 review lanes in other pipelines); 48e6e356a6bfb0a5c68ce3aaaba1ff206fa77af5 (egrp(p3a): high-risk second reviewer, overlap/E3, review canary, levels design); 4afd57fa640476ab5c90b96d66d1012a3c7b4f3c (fix: wai doctor bridges genesis 0.17 CheckStatus::NotApplicable — summary count, Advisory severity, dimmed dash icon); 4b591c13140260cf6489ffb5e51a7ca13e0e8041 (chore(pins): pretender 0.7.0 → 0.13.0 — completes b93939f (ci.yml updated then, pin file missed); caught by ddl's s4 fleet dogfood matrix); 4d401d93229af664449844e48ace159f3a385e7b (deps: genesis-vibes 0.17 (follows 5fc90b0; push blocked by ah-check corpus debt)); 4d46260532228c4eba4296d17273ae9b88a4cb9e (chore(gates): refresh ddl renders + pretender baseline after ticket batch + skill sync); 511c31eeca18879b9b11291520c8ed246d28ffb6 (chore(specs): bind cargo tests to research-management specs; track decision-matrix + orchestration-integrity; genesis tools.toml regeneration); 532c7cb6ed5cc027bc0c45d8041b61da5f07ecfe (release: prep v2026.12.2 — changelog, version bump, docs for new CLI); 7fb809dbeab81f6f432f8c1cd2307a6da14a2903 (egrp(p5): metrics module sources (store/escapes/recall/meta)); 8353224c9f1f6ebb53421f6be79d86cb376e8bdf (adoption: ddl 0.12.0 init --gates — armed pre-commit gates, beads-semantics block, dolt-server-config, status record + brief renders (DDL-44k)); 83c8ac1827c93e68d8db102db45fee312e021654 (fix(ci): update-notice tests under GITHUB_ACTIONS; docs tag runs build-only); 87119db7fe41689bf5f92b277a6c8976d82d063b (beads: EGRP tickets — files metadata as JSON lists, issue-review source prompt, release+reinstall ticket); 95efe5ac7438db3186693639168c04e99576883a (chore(deps): commit genesis-vibes 0.17 lock entry (completes 4d401d9)); 9ac406e89f42e5f1c8ec8edb5d3daebbfb9de7a1 (beads: apply issue-review fixes to EGRP tickets (splits ≤120m, deps, red gates, files, base_commit, x-repo blocks)); 9c4c28cb7b30cdce1fb8d5c01d78eff83bc415c4 (chore(skills): sync incitaciones 0.16.0 — session skill consolidation (close/next/renew/handoff → session)); a0bca97e2ff687e47a8cfbf4492f717d277d9241 (egrp(p1): non-vacuous review gate, spawn --model provenance, metrics+ship-gate designs); a902a284881a0dcbacb34341b970e277f2c741e2 (egrp(p1): review-gate modules + spawn tie wiring (completes a0bca97e)); b1a5d51c9c21293ca2e6b9517ee79a1aeb4630c8 (tickets: ground 9 open gh issues into bd (gh#21,#32,#35,#48,#62,#64,#67,#69,#68)); b38b7b20b5f563682584a3d0aa3070462fa47cef (chore(deps): genesis-vibes 0.15 -> 0.16 (uncommitted_files rename-line contract, tpf 3.7 verified migrated)); b3f0e4916174e9aaf955f5bf1eaa4e6570d4ce65 (tickets: issue-review fixes over the gh-grounded batch (ro5)); b568482eb61092f0aee7bfe318f875dc0c7027de (beads: file EGRP v0.3 implementation tickets (epic + children, phase-ordered)); b7d7ff8c803a7a576d687a9cc392feb4f347e14d (chore(wai): project artifacts — runs, research, reviews, designs, plans, handoffs, pipeline-runs (2026-11-21..12-03)); b93939fbb2a8abd096766b911108771fa5efbce0 (chore(tooling): pin pretender 0.13.0 (local+CI), fix ctx helper under new gate); bb718ea38d5d68162e983c3f7fd1705f01683050 (tickets: close 9 gh-grounded tickets (batch fixes), file 2 follow-ups; refresh renders); be59fdcf095451a968f2bca7d8a8d58f873ad71a (chore: track dont-drift config + seed; ignore dont data and lefthook stubs (.my-hooks)); dc3e86dc8a7e93a278a3ddd1b6b9be645efdbdfb (chore(gates): refresh ddl renders + pretender baseline after ticket batch); f73e858d01c3597fb6f1c66ac706666963a8c456 (chore(whisper): snap — 12-03 session records (gh-ticket grounding, supersession pair)); fa358ff9b6926e8e7d3cef536440564242925c50 (release: v2026.12.1)
- signal: spec change without bead — openspec changes link no tracker id: `add-arbiter-metrics-store` changed 1 days ago, `add-autonomy-levels` changed 1 days ago, `add-feature-ship-gate` changed 1 days ago, `add-init-new-ux` changed 9 days ago, `add-way-typescript-guide` changed 9 days ago

## Sources & freshness

| source | status | observed_at | staleness | detail |
| --- | --- | --- | --- | --- |
| beads | present | 2026-12-12T00:35:27Z | fresh | 23 malformed line(s) skipped in .beads/issues.jsonl |
| git | present | 2026-12-12T00:43:52Z | fresh | none |
| openspec | present | 2026-12-11T20:56:00Z | fresh | none |
| whisper | present | 2026-12-11T17:58:11Z | fresh | none |
| curation | present | 2026-11-18T21:12:08Z | stale | none |

Curation: updated_at 2026-11-18T21:12:08Z; confirmed_at none.

Freshness: generated_at 2026-12-12T14:13:29Z; per-source observed_at and staleness are listed above.
