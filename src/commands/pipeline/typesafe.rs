//! Purpose: TypeSafe System One client for the EGRP G3 severity question and
//! its Stage A mechanical pre-gate (wai-vqd8.30).
//! Responsibilities: ask the `severity_<ID>` choice question against
//! https://api.typesafe.ai/v1/systemone (Bearer `TYPESAFE_API_KEY`, model
//! `jev-latest`), map answers to `SeverityVerdict`, fabricate without an API
//! call when Stage A fails, and mark a `PipelineRun` DEGRADED (EGRP G9) with
//! a persisted reason whenever the key is absent, the request fails, the API
//! answers non-2xx, or the response is unusable. Library module only — the
//! CLI/orchestration wiring is wai-vqd8.22.
//! Rationale: contract is incitaciones
//! `skills/review/references/rule-of-5-universal/references/typesafe-verification.md`
//! (v0.16.0). Doc verdict mapping at this layer: `confirmed` → `Confirmed`,
//! `downgrade` → `Downgraded`, `unconfirmable` → `Confirmed` (doc action for
//! unconfirmable is keep the declared severity — same outcome), Stage A
//! failure → `Fabricated`. Stage A with the ticket's four-string signature: a
//! blank declaration (no cited location/claim) or blank evidence (no quote)
//! fabricates without an API call; quote-vs-artifact whitespace matching
//! stays with findings.rs E1 checks, which already implement it. Confidence
//! routing (CONFIDENCE_GATE 0.8) is Stage C / caller policy (wai-vqd8.22).
//! The HTTP hop is an injectable closure so tests stub it; no test or
//! degradation path touches the network silently.

use std::collections::BTreeMap;

use miette::{Result, miette};
use serde::{Deserialize, Serialize};

use super::model::{DegradedFlag, PipelineRun};

/// POST endpoint (contract constant; edit in the contract doc, not inline).
pub(crate) const SYSTEMONE_URL: &str = "https://api.typesafe.ai/v1/systemone";
/// TypeSafe flagship alias (contract constant).
pub(crate) const MODEL: &str = "jev-latest";
/// Bearer key environment variable (contract constant).
pub(crate) const API_KEY_ENV: &str = "TYPESAFE_API_KEY";

/// The severity question, verbatim from the contract's severity-question
/// section.
const SEVERITY_QUESTION: &str =
    "Is the finding's declared severity correct — is the issue at least as severe as declared?";

/// Severity verdict for one finding's severity question (EGRP G3). Serde
/// labels match the assignment's verdict vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SeverityVerdict {
    /// The issue is real but less severe than declared (doc `downgrade`).
    Downgraded,
    /// The severity is right, understated, or unconfirmable (doc action:
    /// the declared severity stands).
    Confirmed,
    /// Stage A mechanical failure — the claim cites no usable location or
    /// quote; a CRITICAL meta-finding about the reviewer, not the artifact.
    Fabricated,
}

/// Outcome of one HTTP POST: (status code, response body) or a transport
/// error message.
pub(crate) type HttpOutcome = std::result::Result<(u16, String), String>;

/// Injectable HTTP hop: (url, bearer key, json body) → outcome. Production
/// uses `default_post`; tests stub this so no test touches the network.
pub(crate) type HttpPost<'a> = &'a dyn Fn(&str, &str, &str) -> HttpOutcome;

/// One severity question's inputs. The ticket's `severity_question` keeps a
/// four-parameter signature; these ride together past Stage A.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SeverityQuestion<'a> {
    pub(crate) id: &'a str,
    pub(crate) declaration: &'a str,
    pub(crate) claimed_severity: &'a str,
    pub(crate) evidence: &'a str,
}

// ─── wire types (request mirrors the contract's Stage B question shape) ─────

#[derive(Serialize)]
struct SystemOneRequest<'a> {
    model: &'static str,
    state: SeverityState<'a>,
    questions: BTreeMap<String, QuestionWire>,
}

#[derive(Serialize)]
struct SeverityState<'a> {
    findings: Vec<FindingState<'a>>,
}

#[derive(Serialize)]
struct FindingState<'a> {
    id: &'a str,
    claim: &'a str,
    declared_severity: &'a str,
    evidence: &'a str,
}

#[derive(Serialize)]
struct QuestionWire {
    #[serde(rename = "type")]
    kind: &'static str,
    instructions: InstructionsWire,
    criteria: CriteriaWire,
}

#[derive(Serialize)]
struct InstructionsWire {
    finding: &'static str,
    question: &'static str,
}

#[derive(Serialize)]
struct CriteriaWire {
    confirmed: &'static str,
    downgrade: &'static str,
    unconfirmable: &'static str,
}

#[derive(Deserialize)]
struct SystemOneResponse {
    answers: BTreeMap<String, AnswerWire>,
}

#[derive(Deserialize)]
struct AnswerWire {
    choice: String,
}

// ─── Stage A ─────────────────────────────────────────────────────────────────

/// Stage A mechanical pre-gate (no API): a blank declaration (missing
/// location/claim) or blank evidence (missing quote) → `Fabricated` without
/// any request. `None` → send to Stage B; the model judges context.
fn stage_a_gate(declaration: &str, evidence: &str) -> Option<SeverityVerdict> {
    (declaration.trim().is_empty() || evidence.trim().is_empty())
        .then_some(SeverityVerdict::Fabricated)
}

// ─── request/response ────────────────────────────────────────────────────────

/// Build the System One request: one `severity_<ID>` choice question over a
/// one-finding state, mirroring the contract's Stage B question shape.
fn severity_request(q: &SeverityQuestion) -> String {
    let mut questions = BTreeMap::new();
    questions.insert(
        format!("severity_{}", q.id),
        QuestionWire {
            kind: "choice",
            instructions: InstructionsWire {
                finding: "`findings[0]`",
                question: SEVERITY_QUESTION,
            },
            criteria: CriteriaWire {
                confirmed: "The severity is right, or the issue is actually understated",
                downgrade: "The issue is real but less severe than declared; name the correct severity",
                unconfirmable: "Cannot tell from the artifact; keep the declared severity",
            },
        },
    );
    let request = SystemOneRequest {
        model: MODEL,
        state: SeverityState {
            findings: vec![FindingState {
                id: q.id,
                claim: q.declaration,
                declared_severity: q.claimed_severity,
                evidence: q.evidence,
            }],
        },
        questions,
    };
    serde_json::to_string(&request).expect("severity request serialises")
}

/// Map a TypeSafe choice label to a verdict per the contract's response
/// semantics (see module header for the mapping rationale).
fn map_choice(choice: &str) -> Result<SeverityVerdict> {
    match choice {
        "confirmed" => Ok(SeverityVerdict::Confirmed),
        "downgrade" => Ok(SeverityVerdict::Downgraded),
        "unconfirmable" => Ok(SeverityVerdict::Confirmed),
        other => Err(miette!(
            "TypeSafe returned unknown severity choice '{}'",
            other
        )),
    }
}

/// Extract this question's verdict from a 2xx System One response. Answers
/// are keyed by question name; a missing or unknown answer is a protocol
/// failure the caller reports as degradation.
fn parse_verdict(question_id: &str, body: &str) -> Result<SeverityVerdict> {
    let response: SystemOneResponse =
        serde_json::from_str(body).map_err(|e| miette!("TypeSafe response unusable: {}", e))?;
    let answer = response
        .answers
        .get(&format!("severity_{}", question_id))
        .ok_or_else(|| miette!("TypeSafe response missing severity_{} answer", question_id))?;
    map_choice(&answer.choice)
}

// ─── client ──────────────────────────────────────────────────────────────────

/// Ask one severity question over an injected HTTP hop. Degradation paths
/// (key absent, transport error, non-2xx, unusable response) return `Err`
/// whose message is the DEGRADED reason; callers mark the run via
/// `mark_degraded` — never silently skip.
#[allow(dead_code)] // wired into the G3 severity audit by wai-vqd8.22
pub(crate) fn ask_severity(
    q: &SeverityQuestion,
    key: Option<&str>,
    post: HttpPost<'_>,
) -> Result<SeverityVerdict> {
    // Stage A runs first, regardless of key state: a mechanical failure
    // fabricates without any API call.
    if let Some(verdict) = stage_a_gate(q.declaration, q.evidence) {
        return Ok(verdict);
    }
    let key = key.ok_or_else(|| miette!("{} is not set", API_KEY_ENV))?;
    let body = severity_request(q);
    let (status, text) =
        post(SYSTEMONE_URL, key, &body).map_err(|e| miette!("TypeSafe request failed: {}", e))?;
    if !(200..300).contains(&status) {
        return Err(miette!("TypeSafe API returned HTTP {}", status));
    }
    parse_verdict(q.id, &text)
}

/// Production HTTP hop: blocking reqwest with Bearer auth (rustls).
fn default_post(url: &str, bearer: &str, body: &str) -> HttpOutcome {
    let client = reqwest::blocking::Client::new();
    let response = client
        .post(url)
        .bearer_auth(bearer)
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let text = response.text().map_err(|e| e.to_string())?;
    Ok((status, text))
}

/// Ticket entry point: the G3 severity question for one finding. Stage A
/// runs first (mechanical, no API, no key needed); otherwise the key is read
/// from the environment and one request goes out. Degradation paths return
/// `Err` with a reason suitable for `mark_degraded`.
#[allow(dead_code)] // wired into the G3 severity audit by wai-vqd8.22
pub(crate) fn severity_question(
    finding_id: &str,
    declaration: &str,
    claimed_severity: &str,
    evidence: &str,
) -> Result<SeverityVerdict> {
    let q = SeverityQuestion {
        id: finding_id,
        declaration,
        claimed_severity,
        evidence,
    };
    let key = std::env::var(API_KEY_ENV)
        .ok()
        .filter(|k| !k.trim().is_empty());
    ask_severity(&q, key.as_deref(), &default_post)
}

// ─── DEGRADED run flag (EGRP G9) ─────────────────────────────────────────────

/// Mark a run DEGRADED: TypeSafe was unavailable (key absent, request error,
/// non-2xx, unusable response). Never silent — the flag persists in the run
/// yml and `wai pipeline current` shows the reason.
#[allow(dead_code)] // wired into the G3 severity audit by wai-vqd8.22
pub(crate) fn mark_degraded(run: &mut PipelineRun, reason: &str) {
    run.degraded = Some(DegradedFlag {
        reason: reason.to_string(),
        at: chrono::Utc::now().to_rfc3339(),
    });
}
