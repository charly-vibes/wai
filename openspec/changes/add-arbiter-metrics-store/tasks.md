# Tasks: add-arbiter-metrics-store

Sequencing (EXCL-001): slice 1 is wai-vqd8.8 (this change's store, gate-path
writer, bd-export reader, (repo × lane) aggregates, read surface, template
edit). Slices 2 are wai-vqd8.15 (recall) and wai-vqd8.17 (META rate), which
extend the same aggregate fold. wai-vqd8.9 (levels) consumes the JSON
contract and is blocked on this design only. Every task names its spec
scenario and its red→green→refactor cycle; the orchestrator runs the gates,
not the implementing agent.

## 1. Store and event schema (wai-vqd8.8)

- [ ] 1.1 `metrics_event_envelope_hash_chain`: append two events → second
      line's `prev_sha256` equals first line's `sha256`; `seq` contiguous;
      store lock serializes concurrent appends. Red first against a stub
      module, green in `store.rs`/`events.rs`. (Event store req)
- [ ] 1.2 `skip_outcome_requires_ticket_and_expiry`: appending a `skip`
      `gate_outcome` without ticket+expiry is rejected, nothing written;
      out-of-enum or missing `found_by`/`escaped_from` normalizes to
      `unknown` and is retained. (Event append validation req, both
      scenarios)
- [ ] 1.3 `tampered_store_detected`: fixture store with one edited/removed/
      reordered line → `wai pipeline metrics` reports the first broken line,
      emits no aggregates, exits nonzero. (Event store req: hand-edit detected)
- [ ] 1.4 `empty_store_zeroed_aggregates`: absent and eventless store →
      zeroed aggregates, sample size 0, exit 0. (R1: empty store)

## 2. Writers (wai-vqd8.8)

- [ ] 2.1 `gate_path_appends_gate_outcome`: gate evaluation via
      `wai pipeline next` (advance → `gates::evaluate_gates`) appends
      `gate_outcome`; subsequent metrics reflect it; `writer` stamped by
      code. Red: fixture run asserting the appended line; green: writer hook.
      (Event store req: gate-path event → aggregates)
- [ ] 2.2 `bd_export_reader_writes_escape_recorded`: fixture `bd export`
      JSONL → escapes attributed to the closed ticket's (repo × lane),
      unknown/missing provenance kept in the `unknown` bucket, refresh
      idempotent (no duplicates on re-read). (Event append validation req: unknown retained and counted)
- [ ] 2.3 `no_raw_append_verb`: `wai pipeline metrics` exposes only read and
      refresh verbs; append API is `pub(crate)`. (Writers req: no raw-append CLI)

## 3. Aggregates and read surface (wai-vqd8.8)

- [ ] 3.1 `escape_rate_and_human_found_share_per_repo_lane`: fixture events →
      escape rate over stated default window 50 (with `--window` override),
      human-found share, unknown share, sample sizes. Pure fold test in
      `aggregate.rs` — no I/O. (Aggregates per repo×lane req)
- [ ] 3.2 `skip_count_and_delta_reported`: skip events across two windows →
      active skip count + delta, unexpired only. (Aggregates req: skip-count erosion)
- [ ] 3.3 `metrics_json_contract`: `wai pipeline metrics --json` output
      carries every figure with sample size and window; human summary
      mirrors it; exit 0 on empty. (Read surface req: JSON machine-consumable)

## 4. Recall and META (slices 2: wai-vqd8.15, wai-vqd8.17)

- [ ] 4.1 `recall_per_reviewer_model`: canary hit/miss fixtures →
      hits/injected with sample size per model; zero-sample model listed with
      sample size 0, never omitted. Red in `aggregate.rs`. (R2: zero-sample
      model)
- [ ] 4.2 `meta_rate_per_model_and_repo_lane`: `meta_finding` fixtures
      (canary miss, confirmed downgrade) → META rate per reviewer_model and
      per (repo × lane) with review counts. (Aggregates per repo×lane req)

## 5. Consumers

- [ ] 5.1 Template edit (one pass, all three files):
      `src/templates/tdd-ro5.toml` + rendered `.wai/resources/pipelines/`
      copies — quality-ledger step names `wai pipeline metrics --json`, cites
      store values verbatim or `metrics: unavailable`, forbids restating
      numbers. Template-scan test asserts it (pattern: suite_pipeline_template
      tests). (Ledger req: cites metrics)
- [ ] 5.2 `wai doctor` check: store absent or untracked (`.wai/` ignored
      without `!.wai/metrics/` exception) → suggestion. (R1: tracked store)
- [ ] 5.3 Level-evaluator contract (wai-vqd8.9 consumer): documented JSON
      shape accepted as the read-only input; no level state in the store.
      Verified by a test that level evaluation leaves the store unchanged.
      (Levels req: read-only)

## 6. Validation

- [ ] 6.1 `cargo test` green, full suite (regression gate for every slice)
- [ ] 6.2 `openspec validate add-arbiter-metrics-store --strict`
- [ ] 6.3 New source files carry `//!` Purpose/Responsibilities/Rationale
      headers (file-headers); miette errors with diagnostic codes
