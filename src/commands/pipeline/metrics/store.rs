//! Purpose: the Arbiter metrics event store (wai-vqd8.28, EGRP G8) — an
//! append-only, hash-chained JSONL at `.wai/metrics/events.jsonl`.
//! Responsibilities: the typed envelope and payload structs for the six
//! event kinds; the single validating append chokepoint (envelope fields
//! stamped by code, skip outcomes requiring ticket + expiry per G2, seq/ts
//! stamped, the line hashed over canonical JSON, appends serialized under an
//! exclusive lock file); strict load-time verification (1-based contiguous
//! seq, chain linkage, RFC3339 ts, non-empty writer, typed payload matching
//! the kind) that refuses a tampered store naming the first bad line.
//! Rationale: autonomy levels ride on these numbers, so the openspec
//! add-arbiter-metrics-store design funnels every writer through one
//! chokepoint an agent cannot forge — a hand edit breaks the chain and is
//! reported, never honored. Provenance normalization to `unknown` happens at
//! the bd-export reader (`escapes::export_events`); the typed payload structs
//! make enum violations unrepresentable at append time.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use miette::{Diagnostic, IntoDiagnostic, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Event kinds in the store (design table of add-arbiter-metrics-store).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EventKind {
    GateOutcome,
    CanaryInjected,
    CanaryOutcome,
    MetaFinding,
    EscapeRecorded,
    AuditSample,
    AuditDraw,
    AuditBatch,
}

/// Who found an escaped bug (EGRP provenance enum); outside values and
/// missing fields normalize to `unknown` and stay counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum FoundBy {
    Gate,
    Review,
    Agent,
    Human,
    Canary,
    E2E,
    Unknown,
}

impl FoundBy {
    /// Enum value or `unknown` for anything outside the enum.
    pub(crate) fn of(raw: &str) -> Self {
        match raw {
            "gate" => Self::Gate,
            "review" => Self::Review,
            "agent" => Self::Agent,
            "human" => Self::Human,
            "canary" => Self::Canary,
            "e2e" => Self::E2E,
            _ => Self::Unknown,
        }
    }
}

/// The escape source recorded per bug or closed-ticket outcome: the source
/// ticket id, an explicitly cleared provenance (`none`), an unresolvable id
/// (`unknown`), or an absent field (`missing`) — unknown and missing are
/// counted buckets, never dropped (wai-vqd8.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EscapedFrom {
    Ticket(String),
    None,
    Unknown,
    Missing,
}

impl Serialize for EscapedFrom {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Ticket(id) => serializer.serialize_str(id),
            Self::None => serializer.serialize_str("none"),
            Self::Unknown => serializer.serialize_str("unknown"),
            Self::Missing => serializer.serialize_str("missing"),
        }
    }
}

impl<'de> Deserialize<'de> for EscapedFrom {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(match raw.as_str() {
            "none" => Self::None,
            "unknown" => Self::Unknown,
            "missing" => Self::Missing,
            _ => Self::Ticket(raw),
        })
    }
}

/// Canary lane kind (review canaries are the wai-owned slice).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CanaryKind {
    Review,
    Gate,
    Runner,
}

/// Canary verdict: hit (reviewer found the seeded defect) or miss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CanaryVerdict {
    Hit,
    Miss,
}

/// META finding origin (wai-vqd8.17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MetaSource {
    CanaryMiss,
    ConfirmedDowngrade,
}

/// Audit-sample verdict (human supplies it; wai writes the event).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum AuditVerdict {
    Good,
    Escaped,
}

/// Gate outcome tier; `skip` must carry ticket + expiry (G2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum GateVerdict {
    Pass,
    Fail,
    Skip,
}

/// `gate_outcome`: one gate evaluation of one step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct GateOutcomePayload {
    pub(crate) step: String,
    pub(crate) gate: String,
    pub(crate) outcome: GateVerdict,
    pub(crate) ticket: Option<String>,
    pub(crate) expiry: Option<String>,
}

/// `canary_injected`: a seeded defect planted into a review input copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct CanaryInjectedPayload {
    pub(crate) canary_kind: CanaryKind,
    pub(crate) defect_ref: String,
    pub(crate) checkpoint: Option<String>,
    pub(crate) reviewer_model: Option<String>,
}

/// `canary_outcome`: the verdict comparing review findings to the injected
/// defect; `defect_ref` joins the outcome to its injection for recall.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct CanaryOutcomePayload {
    pub(crate) canary_kind: CanaryKind,
    pub(crate) defect_ref: String,
    pub(crate) verdict: CanaryVerdict,
    pub(crate) reviewer_model: String,
    pub(crate) independence: Option<String>,
}

/// `meta_finding`: one META observation about a reviewer model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct MetaFindingPayload {
    pub(crate) source: MetaSource,
    pub(crate) reviewer_model: String,
    pub(crate) finding_ref: String,
}

/// `escape_recorded`: one escape observation or one clean outcome.
///
/// An observation records a bug whose `escaped_from` resolved to a closed
/// source ticket, whose source id is unresolvable (`unknown`), or whose
/// field is absent (`missing`); a clean outcome is a closed ticket that
/// produced no known escape (`escaped_from: none`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct EscapePayload {
    pub(crate) ticket: String,
    pub(crate) escaped_from: EscapedFrom,
    pub(crate) found_by: Option<FoundBy>,
    pub(crate) frozen_scenario: Option<bool>,
    /// Export content hash — refresh dedupes on (ticket, hash).
    pub(crate) export_sha256: Option<String>,
}

/// `audit_sample`: the human audit verdict over one ticket sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct AuditSamplePayload {
    pub(crate) ticket: String,
    pub(crate) verdict: AuditVerdict,
    pub(crate) level: String,
    pub(crate) sampler: String,
    /// The human's free-text observation, when one was supplied.
    pub(crate) note: Option<String>,
}

/// `audit_draw`: one ship-time audit decision over one shipped ticket
/// (wai-vqd8.11) — sampled draws await the human verdict written as
/// `audit_sample` (wai-vqd8.20); unsampled draws keep per-ship totals
/// auditable instead of invisible.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct AuditDrawPayload {
    pub(crate) ticket: String,
    pub(crate) level: String,
    pub(crate) sampled: bool,
}

/// `audit_batch`: the per-ship totals of one ship-step completion — how
/// many tickets the ship sampled over and how many drew an audit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct AuditBatchPayload {
    pub(crate) total: usize,
    pub(crate) sampled: usize,
}

/// Typed payload; the variant determines the envelope `kind` (one source of
/// truth — callers cannot desynchronize kind and payload).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Payload {
    GateOutcome(GateOutcomePayload),
    CanaryInjected(CanaryInjectedPayload),
    CanaryOutcome(CanaryOutcomePayload),
    MetaFinding(MetaFindingPayload),
    EscapeRecorded(EscapePayload),
    AuditSample(AuditSamplePayload),
    AuditDraw(AuditDrawPayload),
    AuditBatch(AuditBatchPayload),
}

impl Payload {
    /// The kind this payload writes as.
    pub(crate) fn kind(&self) -> EventKind {
        match self {
            Self::GateOutcome(_) => EventKind::GateOutcome,
            Self::CanaryInjected(_) => EventKind::CanaryInjected,
            Self::CanaryOutcome(_) => EventKind::CanaryOutcome,
            Self::MetaFinding(_) => EventKind::MetaFinding,
            Self::EscapeRecorded(_) => EventKind::EscapeRecorded,
            Self::AuditSample(_) => EventKind::AuditSample,
            Self::AuditDraw(_) => EventKind::AuditDraw,
            Self::AuditBatch(_) => EventKind::AuditBatch,
        }
    }

    /// The payload as stored JSON: the inner struct only — the envelope's
    /// `kind` field carries the tag.
    pub(crate) fn to_value(&self) -> serde_json::Value {
        let value = match self {
            Self::GateOutcome(p) => serde_json::to_value(p),
            Self::CanaryInjected(p) => serde_json::to_value(p),
            Self::CanaryOutcome(p) => serde_json::to_value(p),
            Self::MetaFinding(p) => serde_json::to_value(p),
            Self::EscapeRecorded(p) => serde_json::to_value(p),
            Self::AuditSample(p) => serde_json::to_value(p),
            Self::AuditDraw(p) => serde_json::to_value(p),
            Self::AuditBatch(p) => serde_json::to_value(p),
        };
        value.expect("payload serializes")
    }

    /// Typed payload of a stored event; a mismatch between kind and payload
    /// is a structural violation the load check rejects.
    pub(crate) fn from_value(kind: EventKind, value: &serde_json::Value) -> Result<Self, String> {
        let parsed = match kind {
            EventKind::GateOutcome => {
                serde_json::from_value::<GateOutcomePayload>(value.clone()).map(Self::GateOutcome)
            }
            EventKind::CanaryInjected => {
                serde_json::from_value::<CanaryInjectedPayload>(value.clone())
                    .map(Self::CanaryInjected)
            }
            EventKind::CanaryOutcome => {
                serde_json::from_value::<CanaryOutcomePayload>(value.clone())
                    .map(Self::CanaryOutcome)
            }
            EventKind::MetaFinding => {
                serde_json::from_value::<MetaFindingPayload>(value.clone()).map(Self::MetaFinding)
            }
            EventKind::EscapeRecorded => {
                serde_json::from_value::<EscapePayload>(value.clone()).map(Self::EscapeRecorded)
            }
            EventKind::AuditSample => {
                serde_json::from_value::<AuditSamplePayload>(value.clone()).map(Self::AuditSample)
            }
            EventKind::AuditDraw => {
                serde_json::from_value::<AuditDrawPayload>(value.clone()).map(Self::AuditDraw)
            }
            EventKind::AuditBatch => {
                serde_json::from_value::<AuditBatchPayload>(value.clone()).map(Self::AuditBatch)
            }
        };
        parsed.map_err(|e| format!("payload does not match {kind:?}: {e}"))
    }
}

/// Hash-chain linkage of one stored line, flattened into the line JSON —
/// the design schema keeps `prev_sha256` / `sha256` at the top level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChainLinks {
    pub(crate) prev_sha256: String,
    pub(crate) sha256: String,
}

/// One stored line: the envelope plus its payload and hash-chain fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Event {
    pub(crate) seq: u64,
    pub(crate) ts: String,
    pub(crate) writer: String,
    pub(crate) run_id: Option<String>,
    pub(crate) repo: Option<String>,
    pub(crate) lane: Option<String>,
    pub(crate) kind: EventKind,
    pub(crate) payload: serde_json::Value,
    #[serde(flatten)]
    pub(crate) chain: ChainLinks,
}

/// A validated event before the chokepoint stamps seq/ts/chain fields.
#[derive(Debug, Clone)]
pub(crate) struct PendingEvent {
    pub(crate) writer: String,
    pub(crate) run_id: Option<String>,
    pub(crate) repo: Option<String>,
    pub(crate) lane: Option<String>,
    pub(crate) payload: Payload,
}

/// Typed payload of a stored event.
pub(crate) fn payload_of(event: &Event) -> Result<Payload, String> {
    Payload::from_value(event.kind, &event.payload)
}

/// Append failure: `Invalid` writes nothing; `Io` may leave a partial line
/// only if the file write itself was interrupted mid-line.
#[derive(Debug, Error, Diagnostic)]
pub(crate) enum AppendError {
    #[error("invalid event: {0}")]
    Invalid(String),
    #[error("store write failed: {0}")]
    Io(String),
}

/// The store file, under the tracked `.wai/metrics/` directory.
pub(crate) fn store_path(project_root: &Path) -> PathBuf {
    crate::config::wai_dir(project_root)
        .join("metrics")
        .join("events.jsonl")
}

fn lock_path(project_root: &Path) -> PathBuf {
    crate::config::wai_dir(project_root)
        .join("metrics")
        .join("events.lock")
}

/// Append one event through the validating chokepoint: G2 skip check, then —
/// under the exclusive store lock — chain linkage over the verified tail,
/// seq/ts/hash stamping, and a single-line write.
pub(crate) fn append(project_root: &Path, event: PendingEvent) -> Result<(), AppendError> {
    validate(&event).map_err(AppendError::Invalid)?;
    let lock = lock_file(project_root)?;
    lock.lock().map_err(|e| AppendError::Io(e.to_string()))?;
    let result = append_locked(project_root, event);
    let _ = lock.unlock();
    result
}

/// Append-time validation over the fields writers must supply.
///
/// Enums are guaranteed by the typed payload; a skip outcome additionally
/// requires its protecting ticket and expiry (G2) or nothing is written.
fn validate(event: &PendingEvent) -> Result<(), String> {
    if event.writer.trim().is_empty() {
        return Err("writer must be a dotted wai code-path id".to_string());
    }
    if let Payload::GateOutcome(gate) = &event.payload
        && gate.outcome == GateVerdict::Skip
        && (gate.ticket.is_none() || gate.expiry.is_none())
    {
        return Err("skip outcome requires ticket + expiry (G2)".to_string());
    }
    Ok(())
}

fn lock_file(project_root: &Path) -> Result<File, AppendError> {
    let dir = store_path(project_root)
        .parent()
        .ok_or_else(|| AppendError::Io("store path has no parent".to_string()))?
        .to_path_buf();
    std::fs::create_dir_all(&dir).map_err(|e| AppendError::Io(e.to_string()))?;
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path(project_root))
        .map_err(|e| AppendError::Io(e.to_string()))
}

fn append_locked(project_root: &Path, event: PendingEvent) -> Result<(), AppendError> {
    let events = load_events(project_root).map_err(|e| AppendError::Io(format!("{e}")))?;
    let prev = events
        .last()
        .map(|e| e.chain.sha256.clone())
        .unwrap_or_default();
    let seq = events.last().map(|e| e.seq + 1).unwrap_or(1);
    let mut stored = Event {
        seq,
        ts: chrono::Utc::now().to_rfc3339(),
        writer: event.writer,
        run_id: event.run_id,
        repo: event.repo,
        lane: event.lane,
        kind: event.payload.kind(),
        payload: event.payload.to_value(),
        chain: ChainLinks {
            prev_sha256: prev,
            sha256: String::new(),
        },
    };
    stored.chain.sha256 = event_sha(&stored);
    let line = serde_json::to_string(&stored).map_err(|e| AppendError::Io(e.to_string()))?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(store_path(project_root))
        .map_err(|e| AppendError::Io(e.to_string()))?;
    writeln!(file, "{line}").map_err(|e| AppendError::Io(e.to_string()))
}

/// Hash of one stored line: sha256 over the canonical JSON of the line sans
/// its own `sha256` field.
fn event_sha(event: &Event) -> String {
    let mut value = serde_json::to_value(event).expect("event serializes");
    if let Some(map) = value.as_object_mut() {
        map.remove("sha256");
    }
    sha256_hex(&canonical(&value).to_string())
}

fn sha256_hex(bytes: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Canonical JSON: object keys sorted recursively, so hashing is stable
/// regardless of field order or serde_json map features.
fn canonical(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            let sorted: BTreeMap<&str, &serde_json::Value> =
                map.iter().map(|(k, v)| (k.as_str(), v)).collect();
            serde_json::Value::Object(
                sorted
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), canonical(v)))
                    .collect(),
            )
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(canonical).collect())
        }
        other => other.clone(),
    }
}

/// Load and fully verify the store, naming the first bad line on refusal.
///
/// An absent or empty file is a valid empty observation. Any structural or
/// chain violation aborts with the first bad line named — no aggregates are
/// ever built from an unverified chain.
pub(crate) fn load_events(project_root: &Path) -> miette::Result<Vec<Event>> {
    let path = store_path(project_root);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).into_diagnostic()?;
    verify_lines(&text)
}

fn verify_lines(text: &str) -> miette::Result<Vec<Event>> {
    let mut events = Vec::new();
    let mut prev_sha = String::new();
    let mut expected_seq: u64 = 1;
    for (idx, line) in text.lines().enumerate() {
        let lineno = idx + 1;
        if line.trim().is_empty() {
            continue;
        }
        let event: Event = serde_json::from_str(line)
            .map_err(|e| miette::miette!("metrics store line {lineno}: not a valid event: {e}"))?;
        if event.seq != expected_seq {
            bail!(
                "metrics store line {lineno}: seq {} breaks contiguity (expected {expected_seq})",
                event.seq
            );
        }
        if event.writer.trim().is_empty() {
            bail!("metrics store line {lineno}: empty writer — envelope incomplete");
        }
        if chrono::DateTime::parse_from_rfc3339(&event.ts).is_err() {
            bail!("metrics store line {lineno}: ts is not RFC3339");
        }
        payload_of(&event).map_err(|e| miette::miette!("metrics store line {lineno}: {e}"))?;
        if event.chain.prev_sha256 != prev_sha {
            bail!(
                "metrics store line {lineno}: tampered — prev_sha256 does not chain to line {prev}",
                prev = lineno.saturating_sub(1).max(1)
            );
        }
        let recomputed = event_sha(&event);
        if event.chain.sha256 != recomputed {
            bail!("metrics store line {lineno}: tampered — sha256 mismatch");
        }
        prev_sha = event.chain.sha256.clone();
        expected_seq += 1;
        events.push(event);
    }
    Ok(events)
}
