---
tags: [pipeline-run:tdd-ro5-2026-12-11-wai-vqd8-30-typesafe-severity-client-degraded-run-flag, pipeline-step:red]
---

RED: command=cargo test typesafe (bin target). expected failure=13 compile errors exactly for the missing behavior: E0609 no field degraded on PipelineRun (x7 literals/tests), E0609 no field degraded on PipelineCurrentPayload, E0432 unresolved DegradedFlag import, E0603 ask_severity visibility cascade, E0106 lifetime cascade. No setup breakage: existing 166 lib tests still compile; failures all reference the new degraded/typesafe surface.
