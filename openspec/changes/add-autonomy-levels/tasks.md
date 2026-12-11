# Tasks: add-autonomy-levels

Sequencing: slice 1 is **wai-vqd8.10** (level state, evaluator, promotion and
escape-rate demotion, lane-allowed oracle) — it needs only the wai-vqd8.8
escape-rate aggregates. Slice 2 is **wai-vqd8.18** (main-health watcher,
breakers, monotone `lower` CLI). Every task names its spec scenario and its
red→green→refactor cycle; the orchestrator runs the gates, not the
implementing agent. Prerequisite flagged to wai-vqd8.8: the metrics fold API
must accept a since-transition window and a frozen-scenario filter (design
Coordination note — parameterization of the existing pure fold, no JSON
contract change).

## 1. Level state (slice 1: wai-vqd8.10)

- [ ] 1.1 `absent_level_file_is_implicit_l0`: no file for a (repo × lane) →
      status and evaluation report L0, no file created; first write only on
      first transition/override. Red against a stub module, green in
      `state.rs`. (Level state storage req: implicit L0)
- [ ] 1.2 `invalid_level_state_fails_safe`: fixture files — unparseable TOML,
      unknown field, `level = "L9"`, repo/lane not slug-matching the
      filename → command errors naming the file; lane-allowed oracle denies
      auto-ship. (Level state storage req: fails safe)
- [ ] 1.3 `transition_writes_one_file_diff_with_reason`: promotion sets
      `level`/`promoted_at`/`reason` (figures named) in exactly that lane's
      file; concurrent evaluations of different lanes serialize per-file
      (flock), never on a global lock. (Level state storage req: one-file
      diff)

## 2. Evaluator (slice 1: wai-vqd8.10)

- [ ] 2.1 `evaluation_is_pure_and_store_is_untouched`: the decision function
      maps (aggregates, state, main-health, now) → at most one transition;
      after a promoting/demoting evaluation the metrics store is
      byte-identical and the level file is the only write. Red: fixture
      fold + spy on the store path. (Evaluation cadence req: both scenarios)
- [ ] 2.2 `level_promotes_after_20_clean_tickets` (ticket's named red gate):
      L0 lane, 20 closed outcomes since last transition, 0 escapes → L1;
      19 outcomes → no transition; one escape in the window → no transition.
      (Promotion rules req: clean record)
- [ ] 2.3 `level_promotes_to_l2_after_50_tickets_below_3pct`: L1 lane, 50
      outcomes at rate < 3% (1/50 = 2%) → L2; rate ≥ 3% → no; unknown-bucket
      closes never count toward the denominator. (Promotion rules req: both
      scenarios)
- [ ] 2.4 `escape_rate_breach_demotes`: L1/L2 lane, rolling last min(50, n)
      (n ≥ 20) at rate > 2% → one-level demotion, reason names rate and
      window, G7 item recorded; n < 20 → no rate demotion; at most one
      transition per evaluation. (Demotion req: breach + one-per-evaluation)
- [ ] 2.5 `ship_close_evaluates_before_lane_allowed_oracle`: in the advance
      path the evaluation runs after metrics events append and before the
      oracle reads the level (oracle sees the fresh verdict). (Evaluation
      cadence req: fresh level)

## 3. Lane allowance (slice 1: wai-vqd8.10)

- [ ] 3.1 `lane_allowed_per_level`: oracle mapping — L0 afk only; L1 afk +
      design only with red-test artifact in the run record; L2 afk + design.
      Structural check on recorded state, no oracle command. (Lane allowance
      req: level mapping)
- [ ] 3.2 `hitl_and_r2_and_unknown_lanes_always_human`: hitl/r2 denied at
      every level including L2; an unmapped future lane default-denies.
      (Lane allowance req: both scenarios)

## 4. Breakers and monotone override (slice 2: wai-vqd8.18)

- [ ] 4.1 `observe_main_records_oracle_verdict`: `wai autonomy observe-main`
      runs the tests-pass oracle on main's tip and appends
      `{ts, commit, verdict, oracle, source}` to tracked
      `main-health.jsonl`; no CI-status API call anywhere. (Main-health req:
      recorded and consumed)
- [ ] 4.2 `main_red_over_24h_demotes_once`: red streak onset ≥ 24h and after
      last transition → one-level demotion + G7 item; same streak does not
      re-fire on later evaluations; green-then-red fires again; absent or
      > 48h-stale observations warn (doctor + status) without demoting.
      (Demotion req: main red + consumed breaker; Main-health req: stale
      warns)
- [ ] 4.3 `frozen_scenario_escape_demotes_once`: `escape_recorded` with
      `frozen_scenario: true` after last transition → one demotion + G7
      item; absent flag never trips; consumed trigger never re-fires.
      (Demotion req: frozen escape + consumed breaker)
- [ ] 4.4 `human_override_cannot_raise_level` (ticket's named red gate):
      `lower` with `--to` equal/above current, or at L0 → nonzero error
      naming the current level, state unchanged; valid lower records
      `override {level, by, at}` and counts as a transition. (Monotone
      override req: rejected + recorded)
- [ ] 4.5 `promotion_resumes_after_override`: lowered lane later meets the
      promotion window since the override → promotes under normal rules;
      the override record remains in state. (Monotone override req: resumes)

## 5. Surfaces

- [ ] 5.1 `autonomy_status_json`: `wai autonomy status --json` reports
      per-(repo × lane) level, last transition, override, main-health
      summary; implicit L0 for absent files; META rate surfaced read-only,
      not thresholded. (Level state + Evaluation reqs)
- [ ] 5.2 `wai doctor` check: `.wai/autonomy/` absent or untracked
      (wholesale-ignored `.wai/` without `!.wai/autonomy/`) → suggestion;
      stale `main-health.jsonl` → warning. (Level state + Main-health reqs)
- [ ] 5.3 Demotion raises a G7 digest item naming the trigger (item recorded
      by the evaluator; rendering stays with the digest tickets).
      (Demotion req: G7 item)

## 6. Validation

- [ ] 6.1 `cargo test` green, full suite (regression gate for every slice)
- [ ] 6.2 `openspec validate add-autonomy-levels --strict`
- [ ] 6.3 New source files carry `//!` Purpose/Responsibilities/Rationale
      headers (file-headers); miette errors with diagnostic codes
