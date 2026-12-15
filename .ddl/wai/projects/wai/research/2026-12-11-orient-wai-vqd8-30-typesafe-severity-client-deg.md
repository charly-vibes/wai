---
tags: [pipeline-run:tdd-ro5-2026-12-11-wai-vqd8-30-typesafe-severity-client-degraded-run-flag, pipeline-step:orient]
---

ORIENT: wai-vqd8.30 TypeSafe severity client + DEGRADED run flag (EGRP G9/G3). Contract: incitaciones typesafe-verification.md v0.16.0 (POST /v1/systemone, jev-latest, Stage A no-API). Existing: findings.rs Finding/E1, model.rs PipelineRun, reqwest 0.12 blocking. Plan: typesafe.rs client, PipelineRun.degraded Option<DegradedFlag> serde-default, current prints DEGRADED, HTTP stubbed in tests.
