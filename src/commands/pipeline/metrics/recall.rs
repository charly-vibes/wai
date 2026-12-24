//! Purpose: reviewer recall per reviewer_model from canary outcomes
//! (wai-vqd8.15, EGRP G8/Q9).
//! Responsibilities: fold `canary_injected` / `canary_outcome` events into
//! recall = hits / injected per reviewer_model with the injected sample
//! size; an unresolved injection (injected, no outcome yet) stays in the
//! denominator; models known only from other events (meta findings, review
//! outcomes of other models) are listed with sample size 0 and no recall
//! figure, never omitted.
//! Rationale: recall is the measured trust in each reviewer model (EGRP
//! Q9, roughly one review in twenty carries a seeded defect per wai-vqd8.6),
//! so a model with no canary samples must stay visible with an explicit
//! zero sample rather than read as 0% or 100%.

use std::collections::BTreeMap;

use serde::Serialize;

use super::store::{CanaryVerdict, Event, Payload};

/// Reviewer model recorded when an event carries none (same fallback the
/// canary gate uses for unstamped spawns).
pub(crate) const DEFAULT_MODEL: &str = "default";

#[derive(Debug, Serialize)]
pub(crate) struct RecallReport {
    pub(crate) per_model: Vec<RecallModelReport>,
}

#[derive(Debug, Serialize)]
pub(crate) struct RecallModelReport {
    pub(crate) reviewer_model: String,
    /// Sample size: canaries injected for this model.
    pub(crate) injected: usize,
    pub(crate) hits: usize,
    /// `None` at sample size 0 — the model is reported, not scored.
    pub(crate) recall: Option<f64>,
}

/// Fold recall per reviewer_model over all canary events (no window: the
/// design states a window only for the escape rate).
pub(crate) fn recall_fold(events: &[Event]) -> RecallReport {
    let mut per_model: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for event in events {
        match super::store::payload_of(event) {
            Ok(Payload::CanaryInjected(injected)) => {
                let model = injected
                    .reviewer_model
                    .unwrap_or_else(|| DEFAULT_MODEL.to_string());
                per_model.entry(model).or_default().0 += 1;
            }
            Ok(Payload::CanaryOutcome(outcome)) => {
                let entry = per_model.entry(outcome.reviewer_model).or_default();
                if outcome.verdict == CanaryVerdict::Hit {
                    entry.1 += 1;
                }
            }
            Ok(Payload::MetaFinding(meta)) => {
                per_model.entry(meta.reviewer_model).or_default();
            }
            _ => {}
        }
    }
    let per_model = per_model
        .into_iter()
        .map(|(reviewer_model, (injected, hits))| RecallModelReport {
            recall: (injected > 0).then_some(hits as f64 / injected as f64),
            injected,
            hits,
            reviewer_model,
        })
        .collect();
    RecallReport { per_model }
}
