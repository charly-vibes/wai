//! Purpose: structured review findings + mechanically checked E1 evidence
//! (wai-vqd8.3, EGRP G4/G9).
//! Responsibilities: model the incitaciones finding record (id, severity,
//! location, kind, evidence_level, evidence, status, resolution), parse and
//! serialize it as a fenced `egrp-findings` JSON block carried in a review
//! artifact body, verify E1 quotes against the working tree with
//! whitespace-normalised matching at the cited location, and split gate-view
//! evaluation into blocking failures vs non-blocking notes.
//! Rationale: severity labels were self-declared counts; per-finding
//! structure lets the fix-review exit block only open high+ findings whose
//! quote is machine-checked (E1), demoting failed checks to E0 without ever
//! blocking, and keeps count-only reviews loading unchanged.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Fence opening a findings block: ```egrp-findings\n{json}\n```.
const FINDINGS_FENCE: &str = "```egrp-findings";

/// A parsed findings block: `{"findings": [...]}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct FindingsBlock {
    pub(crate) findings: Vec<Finding>,
}

/// One review finding (incitaciones record, EGRP v0.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Finding {
    pub(crate) id: String,
    pub(crate) severity: Severity,
    pub(crate) location: Location,
    /// G9 finding kind: what the claim is about.
    pub(crate) kind: FindingKind,
    /// Evidence level; E1 = quote mechanically checkable by wai.
    pub(crate) evidence_level: EvidenceLevel,
    /// Quote / falsifier; for E1 it must occur at the cited location.
    pub(crate) evidence: String,
    pub(crate) status: FindingStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) resolution: Option<String>,
}

/// Where the finding's evidence lives (project-root-relative path + line).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Location {
    pub(crate) path: String,
    pub(crate) line: u32,
}

/// Finding severity (EGRP G4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Severity {
    Critical,
    High,
    Medium,
    Low,
}

/// G9 finding kind: presence (claim true), false-statement (claim wrong),
/// absence (claim something is missing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum FindingKind {
    Presence,
    FalseStatement,
    Absence,
}

/// Evidence level E0–E3 (E2/E3 checks are wai-vqd8.4, out of scope here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum EvidenceLevel {
    #[serde(rename = "E0")]
    E0,
    #[serde(rename = "E1")]
    E1,
    #[serde(rename = "E2")]
    E2,
    #[serde(rename = "E3")]
    E3,
}

/// Resolution status of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum FindingStatus {
    Open,
    Resolved,
    Deferred,
}

impl Severity {
    /// Whether the severity blocks when unresolved with verified evidence.
    pub(crate) fn is_high_plus(self) -> bool {
        matches!(self, Severity::Critical | Severity::High)
    }
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Severity::Critical => "critical",
            Severity::High => "high",
            Severity::Medium => "medium",
            Severity::Low => "low",
        };
        f.write_str(s)
    }
}

impl std::fmt::Display for EvidenceLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            EvidenceLevel::E0 => "E0",
            EvidenceLevel::E1 => "E1",
            EvidenceLevel::E2 => "E2",
            EvidenceLevel::E3 => "E3",
        };
        f.write_str(s)
    }
}

/// Parse the `egrp-findings` fenced JSON block from artifact content.
/// Count-only reviews (no block) parse as empty — backward compatible. A
/// present but malformed block is an error the caller reports as a note.
pub(crate) fn parse_findings(content: &str) -> Result<Vec<Finding>, String> {
    let Some(start) = content.find(FINDINGS_FENCE) else {
        return Ok(Vec::new());
    };
    let after_fence = &content[start + FINDINGS_FENCE.len()..];
    let Some(end) = after_fence.find("```") else {
        return Err("unclosed egrp-findings fence".to_string());
    };
    let json = after_fence[..end].trim();
    serde_json::from_str::<FindingsBlock>(json)
        .map(|b| b.findings)
        .map_err(|e| format!("invalid egrp-findings JSON: {e}"))
}

/// Serialize findings back into the fenced block form.
// Used by round-trip tests today; production writers arrive with the
// evidence-gate slices (wai-vqd8.4/.22).
#[allow(dead_code)]
pub(crate) fn serialize_findings(findings: &[Finding]) -> String {
    let block = FindingsBlock {
        findings: findings.to_vec(),
    };
    let json = serde_json::to_string(&block).unwrap_or_else(|_| "{}".to_string());
    format!("{FINDINGS_FENCE}\n{json}\n```")
}

/// Outcome of an E1 quote check.
pub(crate) struct E1Outcome {
    /// True when the quote was found at the cited location (±2 lines).
    pub(crate) checked: bool,
    /// Human-readable detail for gate notes.
    pub(crate) detail: String,
}

/// Verify an E1 finding: its `evidence` quote must occur at the cited
/// location in the working tree (project_root + location.path),
/// whitespace-normalised on both sides (all whitespace runs collapse to a
/// single space, so line breaks and indentation drift do not matter).
pub(crate) fn verify_e1(finding: &Finding, project_root: &Path) -> E1Outcome {
    let path = project_root.join(&finding.location.path);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return E1Outcome {
            checked: false,
            detail: format!("evidence file {} unreadable", finding.location.path),
        };
    };
    let (needle, _) = normalise(&finding.evidence);
    if needle.trim().is_empty() {
        return E1Outcome {
            checked: false,
            detail: "empty evidence quote".to_string(),
        };
    }
    let (haystack, line_of) = normalise(&text);
    let Some(pos) = haystack.find(&needle) else {
        return E1Outcome {
            checked: false,
            detail: format!("quote not found in {}", finding.location.path),
        };
    };
    let cited = finding.location.line;
    let found = line_of.get(pos).copied().unwrap_or(cited);
    if found.abs_diff(cited) <= 2 {
        E1Outcome {
            checked: true,
            detail: format!("quote verified at {}:{found}", finding.location.path),
        }
    } else {
        E1Outcome {
            checked: false,
            detail: format!(
                "quote found at line {found} but cited line {cited} in {}",
                finding.location.path
            ),
        }
    }
}

/// Collapse every whitespace run to a single space; also return the 1-based
/// source line each normalised char came from (collapsed runs map to the
/// line of their first whitespace char).
fn normalise(text: &str) -> (String, Vec<u32>) {
    let (mut out, mut lines) = (String::with_capacity(text.len()), Vec::new());
    let (mut line, mut in_ws) = (1u32, false);
    for ch in text.chars() {
        if ch == '\n' {
            line += 1;
        }
        if ch.is_whitespace() {
            if !in_ws {
                out.push(' ');
                lines.push(line);
                in_ws = true;
            }
        } else {
            out.push(ch);
            lines.push(line);
            in_ws = false;
        }
    }
    (out, lines)
}

/// Gate-view evaluation of a review's findings (wai-vqd8.3): open high+
/// findings whose E1 quote verifies BLOCK at the fix-review exit; failed E1
/// checks demote the finding to E0 (note only); open high+ findings without
/// checked E1 evidence are notes. E0 findings never block.
pub(crate) struct FindingsEval {
    pub(crate) blocking: Vec<String>,
    pub(crate) notes: Vec<String>,
}

/// Evaluate findings for gate consumption, naming `review` in every message.
pub(crate) fn evaluate_findings(
    findings: &[Finding],
    review: &str,
    project_root: &Path,
) -> FindingsEval {
    let mut eval = FindingsEval {
        blocking: Vec::new(),
        notes: Vec::new(),
    };
    for f in findings {
        if !(f.severity.is_high_plus() && f.status == FindingStatus::Open) {
            continue;
        }
        if f.evidence_level != EvidenceLevel::E1 {
            eval.notes.push(format!(
                "note: review '{review}' finding '{}' is {} + open but evidence_level is {} \
                 (not machine-checked) — non-blocking",
                f.id, f.severity, f.evidence_level
            ));
            continue;
        }
        let outcome = verify_e1(f, project_root);
        if outcome.checked {
            eval.blocking.push(format!(
                "review '{review}' finding '{}' ({} + open) cites VERIFIED E1 evidence \
                 ({}) — mark it resolved (with a re-review) or fix it before advancing",
                f.id, f.severity, outcome.detail
            ));
        } else {
            eval.notes.push(format!(
                "note: review '{review}' finding '{}' E1 check FAILED ({}) — \
                 demoted to E0, non-blocking",
                f.id, outcome.detail
            ));
        }
    }
    eval
}
