---
tags: [pipeline-run:tdd-ro5-2026-12-11-wai-vqd8-30-typesafe-severity-client-degraded-run-flag, pipeline-step:green]
---

GREEN wai-vqd8.30: edits in this step — model.rs: added DegradedFlag{reason,at} + PipelineRun.degraded: Option<DegradedFlag> with #[serde(default)] (12 fields total, stays in baselined advisory class); remaining planned: PipelineRun literals get degraded: None (start.rs, tests_gates x2, tests_coverage_oracle x2), json.rs PipelineCurrentPayload.degraded: Option<String>, current.rs maps run flag to payload, queries.rs prints DEGRADED: <reason> in human output + current_none constructor, typesafe.rs fix lifetime fallout if any. Then narrow cargo test typesafe green.
