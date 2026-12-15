---
tags: [pipeline-run:tdd-ro5-2026-12-11-wai-vqd8-5-14-6-high-risk-second-reviewer-overlap-e3-review-canaries, pipeline-step:green]
---

GREEN: implement the declared APIs — overlap.rs (match key normalised path+kind, quote only when both E1; weak==correlated when model_a==model_b incl. both None; N=nA*nB/common), canary.rs (RandomState-seeded roll; copy-only injection; record keyed by spawn name with run_id stamp; verify-step META miss), risk.rs already staged; ProceduralGate.{require_second_reviewer,canary_check} dispatched from review_gate_failures; procedural tier condition extended in gates.rs. Narrow check stays cargo check --tests (spawn backend lanes are operator-driven; run parked at GREEN step for the --lane test checkpoint).
