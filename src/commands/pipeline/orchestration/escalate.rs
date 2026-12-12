//! Purpose: the single escalation filing path to bd (wai-vqd8.25, EGRP G7) —
//! non-G7 escalations and e2e failures become bd tickets, de-duplicated by
//! fingerprint instead of blocking.
//! Responsibilities: build the fingerprint (repo + finding kind + normalized
//! location), scan the cheap `.beads/issues.jsonl` read (the same
//! gates_skips reader) for an open ticket carrying it — that ticket gets a
//! note appended and no duplicate is created — otherwise file a new ticket
//! via `bd create` with lane + estimate_minutes metadata per repo
//! conventions, carrying `found_by`/`escaped_from` when the payload has
//! them. The bd subprocess sits behind the `BdRunner` seam so tests never
//! invoke real bd; production shells out to `bd` exactly like the rest of
//! wai (`Command::new("bd")` in the run's directory).
//! Rationale: G7 — everything outside the closed escalation list must land
//! in a ticket; a silent duplicate hides real work and a re-filed closed
//! finding must stay visible, so only open-fingerprint matches de-dup.
//!
//! Test-only for now (wai-vqd8.25): the filing path ships before its
//! production callers. Follow-up tickets that wire real escalations into
//! the gates un-gate this module by dropping the `#[cfg(test)]` on
//! `mod escalate;` in orchestration/mod.rs.

use std::path::Path;

use miette::{Result, miette};

use crate::commands::pipeline::gates_skips::bead_ledger;

/// Lane stamped on auto-filed escalation tickets (the autonomous lane;
/// hitl/r2 findings stay human-routed by design).
const ESCALATION_LANE: &str = "afk";

/// Minute estimate stamped on auto-filed escalation tickets, matching the
/// smallest unit used by hand-filed tickets in this repo.
const ESCALATION_ESTIMATE_MINUTES: u64 = 30;

/// Statuses that end a ticket: only these let the same fingerprint file anew.
const TERMINAL_STATUSES: [&str; 2] = ["closed", "resolved"];

/// An escalation to file as a bd ticket (wai-vqd8.25, EGRP G7); callers
/// pass the payload, this module owns the filing path.
pub(crate) struct Escalation {
    /// Repo the finding belongs to (fingerprint component).
    pub(crate) repo: String,
    /// Finding kind (fingerprint component), e.g. `issue-review` or
    /// `e2e-failure`.
    pub(crate) kind: String,
    /// Location of the finding; normalized before fingerprinting.
    pub(crate) location: String,
    /// Ticket title.
    pub(crate) title: String,
    /// Description pieces, joined by blank lines into the ticket body.
    pub(crate) body_pieces: Vec<String>,
    /// Provenance, e.g. `e2e`; stored as ticket metadata.
    pub(crate) found_by: Option<String>,
    /// Source ticket when the escape is attributable; stored as metadata.
    pub(crate) escaped_from: Option<String>,
}

/// Outcome of filing one escalation.
pub(crate) enum Filing {
    /// A new ticket was created with this id.
    Created(String),
    /// An open ticket with the same fingerprint got the note; no duplicate.
    Noted(String),
}

/// The bd invocation seam: production shells out to `bd`, tests record.
pub(crate) trait BdRunner {
    /// Run `bd <args>` in `project_root`; success yields trimmed stdout.
    fn run(&self, project_root: &Path, args: &[String]) -> std::result::Result<String, String>;
}

/// Production runner: spawns `bd` like every other wai bd invocation.
/// Constructed by production callers (follow-up tickets); tests use the
/// recording runner, so the allow keeps the seam's production half compiled.
#[allow(dead_code)]
pub(crate) struct BdCli;

impl BdRunner for BdCli {
    fn run(&self, project_root: &Path, args: &[String]) -> std::result::Result<String, String> {
        let output = std::process::Command::new("bd")
            .args(args)
            .current_dir(project_root)
            .output()
            .map_err(|error| format!("bd spawn failed: {error}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("bd {args:?} failed: {stderr}"));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}

/// File `esc` in `project_root`: an open ticket with the same fingerprint
/// gets a note appended, otherwise `bd create` files a new one.
pub(crate) fn escalate(project_root: &Path, esc: &Escalation, bd: &dyn BdRunner) -> Result<Filing> {
    let fingerprint = fingerprint(&esc.repo, &esc.kind, &esc.location);
    let ledger = bead_ledger(project_root);
    if let Some(id) = open_ticket_with_fingerprint(&ledger, &fingerprint) {
        let args = note_args(&id, esc, &fingerprint);
        bd.run(project_root, &args)
            .map_err(|error| miette!("escalation note failed for {id}: {error}"))?;
        return Ok(Filing::Noted(id));
    }
    let args = create_args(esc, &fingerprint);
    let stdout = bd
        .run(project_root, &args)
        .map_err(|error| miette!("escalation create failed: {error}"))?;
    match created_id(&stdout) {
        Some(id) => Ok(Filing::Created(id)),
        None => Err(miette!("escalation create returned no issue id: {stdout}")),
    }
}

/// Fingerprint of a finding: repo + kind + location, normalized, so path,
/// case, and separator variants of the same finding collide (the de-dup
/// key stored in ticket metadata).
pub(crate) fn fingerprint(repo: &str, kind: &str, location: &str) -> String {
    format!(
        "{}:{}:{}",
        normalize(repo),
        normalize(kind),
        normalize(location)
    )
}

/// Consistent form of one fingerprint component: trimmed, lowercased,
/// backslashes folded to `/`, repeated separators collapsed.
fn normalize(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// Id of the first open ledger ticket whose metadata carries `fingerprint`;
/// `None` when only terminal (or no) records match, so a new ticket files.
fn open_ticket_with_fingerprint(ledger: &str, fingerprint: &str) -> Option<String> {
    for line in ledger.lines() {
        let Ok(record) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if metadata_fingerprint(&record) != Some(fingerprint) {
            continue;
        }
        if !record_is_open(&record) {
            continue;
        }
        match record.get("id").and_then(serde_json::Value::as_str) {
            Some(id) => return Some(id.to_string()),
            None => continue,
        }
    }
    None
}

/// The `metadata.fingerprint` string of a ledger record, if well-formed.
fn metadata_fingerprint(record: &serde_json::Value) -> Option<&str> {
    record.get("metadata")?.get("fingerprint")?.as_str()
}

/// Whether a record's status is non-terminal; a missing status counts as
/// open so the note lands rather than a duplicate being created.
fn record_is_open(record: &serde_json::Value) -> bool {
    match record.get("status").and_then(serde_json::Value::as_str) {
        Some(status) => !TERMINAL_STATUSES.contains(&status),
        None => true,
    }
}

/// `bd create` arguments: title, joined description, metadata JSON, and
/// `--json` so the created id can be extracted from stdout.
fn create_args(esc: &Escalation, fingerprint: &str) -> Vec<String> {
    vec![
        "create".to_string(),
        "--title".to_string(),
        esc.title.clone(),
        "--description".to_string(),
        esc.body_pieces.join("\n\n"),
        "--metadata".to_string(),
        metadata_json(esc, fingerprint),
        "--json".to_string(),
    ]
}

/// `bd update` arguments appending the de-dup note to the matched ticket.
fn note_args(id: &str, esc: &Escalation, fingerprint: &str) -> Vec<String> {
    vec![
        "update".to_string(),
        id.to_string(),
        "--append-notes".to_string(),
        format!("escalation re-filed {}: {}", fingerprint, esc.title),
    ]
}

/// Metadata JSON per repo conventions: lane + estimate_minutes plus the
/// fingerprint, and `found_by`/`escaped_from` when the payload carries them.
fn metadata_json(esc: &Escalation, fingerprint: &str) -> String {
    let mut metadata = serde_json::Map::new();
    metadata.insert("lane".to_string(), serde_json::Value::from(ESCALATION_LANE));
    metadata.insert(
        "estimate_minutes".to_string(),
        serde_json::Value::from(ESCALATION_ESTIMATE_MINUTES),
    );
    metadata.insert(
        "fingerprint".to_string(),
        serde_json::Value::from(fingerprint),
    );
    if let Some(found_by) = &esc.found_by {
        metadata.insert(
            "found_by".to_string(),
            serde_json::Value::from(found_by.as_str()),
        );
    }
    if let Some(escaped_from) = &esc.escaped_from {
        metadata.insert(
            "escaped_from".to_string(),
            serde_json::Value::from(escaped_from.as_str()),
        );
    }
    serde_json::Value::Object(metadata).to_string()
}

/// Issue id from `bd create --json` output (object or first array element).
fn created_id(stdout: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(stdout).ok()?;
    let issue = if value.is_array() {
        value.get(0)?
    } else {
        &value
    };
    issue.get("id")?.as_str().map(str::to_string)
}
