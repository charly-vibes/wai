//! Purpose: second-reviewer finding-set overlap (wai-vqd8.14, EGRP G6/Q6).
//! Responsibilities: match two reviews' parsed findings by normalised
//! location path + exact cited line + kind (+ normalised evidence quote
//! when BOTH are E1), report agreement (E3) tagged weak when both checkpoints ran the same
//! model, the Lincoln–Petersen capture–recapture estimate N = |A|·|B|/|A∩B|
//! (tagged correlated — a lower bound — when same model), and the
//! INSUFFICIENT verdict when the intersection is empty.
//! Rationale: two reviewers' overlap estimates the defect population both
//! missed; same-model agreement is correlated and therefore weak evidence,
//! so it must be labeled as such instead of counting as independent
//! confirmation. Count-only reviews (no findings block) are skipped by the
//! caller with a note — they are never evidence either way.

use crate::commands::pipeline::findings::{EvidenceLevel, Finding};

/// Overlap verdict for one review pair. `common` lists the agreed findings'
/// ids as found in `a`; `insufficient` is the m = 0 case (the estimate is
/// undefined — the gate must demand one more reviewer, never pass).
#[derive(Debug, PartialEq)]
pub(crate) struct OverlapResult {
    pub(crate) common: Vec<String>,
    pub(crate) only_a: Vec<String>,
    pub(crate) only_b: Vec<String>,
    /// Agreement on at least one finding (E3, independent corroboration).
    pub(crate) e3: bool,
    /// Both checkpoints ran the same model (incl. both backend-default).
    pub(crate) weak: bool,
    /// Lincoln–Petersen estimate |A|·|B|/|A∩B|; `None` when |A∩B| = 0.
    pub(crate) capture_recapture: Option<f64>,
    /// Same model → the estimate is a correlated lower bound.
    pub(crate) correlated: bool,
    /// Intersection empty: overlap cannot be estimated.
    pub(crate) insufficient: bool,
}

/// Match two reviews' finding sets. `model_a`/`model_b` are the spawning
/// checkpoints' `tie.model` stamps; equality (including both `None`) makes
/// the agreement weak and the estimate correlated.
///
/// Greedy one-to-one matching: each `b` finding joins at most one pair, so
/// |A∩B| counts distinct agreements. `pending` shrinks as matches are
/// consumed; the survivors are `only_b`.
pub(crate) fn overlap(
    a: &[Finding],
    b: &[Finding],
    model_a: Option<&str>,
    model_b: Option<&str>,
) -> OverlapResult {
    let mut pending: Vec<&Finding> = b.iter().collect();
    let matched: Vec<bool> = a
        .iter()
        .map(
            |f| match pending.iter().position(|g| findings_match(f, g)) {
                Some(pos) => {
                    pending.remove(pos);
                    true
                }
                None => false,
            },
        )
        .collect();
    let common: Vec<String> = a
        .iter()
        .zip(&matched)
        .filter(|(_, hit)| **hit)
        .map(|(f, _)| f.id.clone())
        .collect();
    let only_a: Vec<String> = a
        .iter()
        .zip(&matched)
        .filter(|(_, hit)| !**hit)
        .map(|(f, _)| f.id.clone())
        .collect();
    let only_b: Vec<String> = pending.iter().map(|g| g.id.clone()).collect();
    let same_model = model_a == model_b;
    let intersection = common.len();
    OverlapResult {
        common,
        only_a,
        only_b,
        e3: intersection > 0,
        weak: same_model,
        capture_recapture: (intersection > 0)
            .then_some((a.len() as f64) * (b.len() as f64) / (intersection as f64)),
        correlated: same_model,
        insufficient: intersection == 0,
    }
}

/// Two findings describe the same defect when their normalised location
/// paths, cited lines, and kinds agree exactly — plus, when BOTH carry E1
/// evidence, their whitespace-normalised quotes must agree too (E0 quotes
/// are not machine-checkable, so they never participate). No line
/// tolerance: findings about different defects in one file must not merge.
fn findings_match(a: &Finding, b: &Finding) -> bool {
    if normalise_path(&a.location.path) != normalise_path(&b.location.path) {
        return false;
    }
    if a.location.line != b.location.line {
        return false;
    }
    if std::mem::discriminant(&a.kind) != std::mem::discriminant(&b.kind) {
        return false;
    }
    if a.evidence_level == EvidenceLevel::E1 && b.evidence_level == EvidenceLevel::E1 {
        return normalise_quote(&a.evidence) == normalise_quote(&b.evidence);
    }
    true
}

/// Path normalisation for matching: trimmed, separators unified. Case is
/// kept — file systems are case-sensitive on the supported platform.
fn normalise_path(path: &str) -> String {
    path.trim().replace('\\', "/")
}

/// Collapse every whitespace run to a single space so line breaks and
/// indentation drift in an E1 quote do not split a match.
fn normalise_quote(quote: &str) -> String {
    quote.split_whitespace().collect::<Vec<_>>().join(" ")
}
