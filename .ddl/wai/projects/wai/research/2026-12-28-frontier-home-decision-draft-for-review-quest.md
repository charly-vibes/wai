# Frontier home decision (draft for review)

Question: does a `frontier` library exist — one producing a list of facts about
code (import/impact facts) used for prediction scoring and as a shared fact
source that tools like Pretender and testaruda would read? If not, where should
the fact format live?

## Sources searched

- `site:github.com charly-vibes frontier` — no frontier repo; only the org profile/homepage.
- `charly-vibes frontier rust` — org site, genesis, dulce-de-leche ecosystem map; no frontier.
- `site:github.com charly-vibes` + GitHub topic page — repos found: espectacular, wild, sunshine,
  dont, sad, incitaciones, bajan, vampiro, sunset, dulce-de-leche, gently, pretender, tRAGar,
  fotos, homebrew-charly, genesis, wai, khipu, testaruda. No `frontier`.
- `crates.io frontier agent architecture facts` — unrelated crates (`ai-agents-facts`,
  `ApodexAI/FrontierAgent`); nothing by charly-vibes.
- dulce-de-leche ecosystem map (complete active-tool list) — wai, dont, espectacular, pretender,
  sad, testaruda, vampiro, wild, bajan; planned: specodelic, funkalization. No frontier.
- Local tree: `fd` depth≤5 + Cargo.toml crate-name grep under /var/home/sasha/para — only
  espectacular's `ah`. (Pre-verified before this search.)
- Closest name hit: interplay-adversarial/interplay PR #145 "frontier graph store" — different
  org, unrelated to charly-vibes.

## Findings

No public repo or crate named `frontier` exists in the charly-vibes ecosystem or under
/var/home/sasha/para. The design conversation's "your `frontier` library" is aspirational:
no artifact backs it today.

The relevant existing artifact: testaruda commit a6450ee (2026-12-27) shipped "file-to-file
source edges + unknown-coverage fail-safe + versioned graph export". That versioned source-edge
graph is exactly the fact format frontier would provide.

## Recommendation

Adopt testaruda's versioned graph export as the frontier fact home (option a). A standalone
frontier crate (option b) would duplicate a format that already exists — versioned and
hash-deduped — inside a tool both Pretender and testaruda already touch. Consumers read
testaruda's exported graph directly. If the format outgrows testaruda (a second producer or
a consumer that should not depend on testaruda), extract a crate then; a crate born now would
be a shim over testaruda's export.

## What this unblocks

- Prediction scoring (rule 4) stays gated on the 10-change replay: the fact source exists,
  but scoring rules wait for replay evidence before activation.
- The bypass-check requirement (rule 5) is already satisfied by compiler/test-run routes;
  no frontier work is a prerequisite there.
- Pretender and testaruda can converge on one fact source (testaruda's graph export) now,
  with no new repo to stand up or maintain.

## Reversal cost

Low — adopting a graph format is reversible. Pointing consumers at testaruda's export is a
read-path change; extracting a standalone crate later is mechanical once a second producer
or consumer justifies it.

