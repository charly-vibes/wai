# Change: Add `way typescript` guide topic

## Why

gh#62: TypeScript repos adopting wai have no guided path to typed linting.
Agents configuring TypeScript with an LLM routinely enable the whole
`strictTypeChecked` tier at once (churn storm), suppress errors with inline
`eslint-disable`/`as any`, and mis-declare ambient globals with `let`. A
`wai way typescript` facilitation guide encodes the recommended staged path:
`recommended` + three typed rules first, strict tsconfig flags, one
bracket-access convention, underscore-prefix unused policy, `declare var`
ambient globals, and honest `unknown` widening at untrusted boundaries.

## What Changes

- New `wai way typescript` guide topic (additive, non-breaking).
- Facilitation guide covering:
  - `typescript-eslint` `recommended` + three typed rules first:
    `no-floating-promises`; `switch-exhaustiveness-check` with
    `considerDefaultExhaustiveForUnions: true`; `no-unnecessary-condition`.
  - Strict tsconfig flags (`strict`, `noUncheckedIndexedAccess`,
    `noImplicitOverride`, `exactOptionalPropertyTypes`,
    `noFallthroughCasesInSwitch`).
  - Bracket-access convention for index-signature / dollar-path state.
  - Underscore-prefix policy for unused code, aligned between `tsc` and
    eslint ignore patterns.
  - `declare var` (not `let`/`const`) for ambient globals.
  - Honest widening (`unknown` + validation) at untrusted boundaries instead
    of inline disables.
  - Staged adoption plan; the full `strictTypeChecked` tier is deferred.
- `guide_typescript(repo_root)` detection (tsconfig.json / eslint config)
  substituted into the `{typescript_status}` placeholder.
- Topic registered in `AVAILABLE_TOPICS` and `print_topic_guide`.

## Impact

- Affected specs: new `typescript guide` requirement under `cli-core` (delta,
  ADDED only).
- Affected code: new `commands/way/guide/typescript.rs`; registration in
  `commands/way/guide/mod.rs` and `commands/way/mod.rs`; one docs line.
- No breaking changes: new topic name only; existing topics and behavior
  unchanged.
