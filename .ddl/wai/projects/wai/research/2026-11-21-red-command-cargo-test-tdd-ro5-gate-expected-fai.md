---
tags: [pipeline-run:tdd-ro5-2026-11-21-doctor-check-tdd-ro5-gate-rule-presence, pipeline-step:red]
---

RED: command=cargo test tdd_ro5_gate; expected failure=tdd_ro5_gate_warns_when_opted_in_and_rule_missing + tdd_ro5_gate_fix_installs_rule panics against stub (missing warn + missing fix); observed 2 passed/2 failed
