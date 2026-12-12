//! Purpose: unit tests for the escalation filing path (wai-vqd8.25, EGRP
//! G7). Responsibilities: pin fingerprint de-dup against the cheap
//! `.beads/issues.jsonl` read (open match appends a note, terminal match
//! files anew), the exact `bd create` argument schema (lane +
//! estimate_minutes + fingerprint metadata), e2e provenance metadata
//! (found_by / escaped_from), and location normalization stability. `bd` is
//! never invoked for real: a recording runner stands in for the CLI.
//! Rationale: this path is the arbiter's only write to bd; a wrong
//! fingerprint silently duplicates tickets, so the schema and match rules
//! are pinned against a temp ledger without touching a live database.

use std::cell::RefCell;
use std::path::Path;

use super::escalate::{BdRunner, Escalation, Filing, escalate, fingerprint};

/// bd runner that records every invocation instead of spawning the CLI.
/// Success stdout mimics real `bd create --json` (the created issue object);
/// the note path ignores stdout.
struct RecordingBd {
    calls: RefCell<Vec<Vec<String>>>,
    next_id: String,
}

impl BdRunner for RecordingBd {
    fn run(&self, _project_root: &Path, args: &[String]) -> Result<String, String> {
        self.calls.borrow_mut().push(args.to_vec());
        Ok(format!(r#"{{"id": "{}"}}"#, self.next_id))
    }
}

fn recording_bd(next_id: &str) -> RecordingBd {
    RecordingBd {
        calls: RefCell::new(Vec::new()),
        next_id: next_id.to_string(),
    }
}

fn temp_root() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn write_ledger(root: &Path, body: &str) {
    let beads = root.join(".beads");
    std::fs::create_dir_all(&beads).unwrap();
    std::fs::write(beads.join("issues.jsonl"), format!("{body}\n")).unwrap();
}

fn ledger_record(id: &str, status: &str, fingerprint: &str) -> String {
    format!(
        r#"{{"_type":"issue","id":"{id}","status":"{status}","metadata":{{"fingerprint":"{fingerprint}"}}}}"#
    )
}

/// A non-e2e escalation payload (callers in follow-ups pass their own).
fn escalation() -> Escalation {
    Escalation {
        repo: "wai".to_string(),
        kind: "issue-review".to_string(),
        location: "src/foo.rs:42".to_string(),
        title: "ALIGN-004: unhandled escalation".to_string(),
        body_pieces: vec!["found in review".to_string(), "ALIGN-004".to_string()],
        found_by: None,
        escaped_from: None,
    }
}

fn created_id(filing: &Filing) -> Option<&str> {
    match filing {
        Filing::Created(id) => Some(id),
        Filing::Noted(_) => None,
    }
}

fn noted_id(filing: &Filing) -> Option<&str> {
    match filing {
        Filing::Noted(id) => Some(id),
        Filing::Created(_) => None,
    }
}

/// The parsed JSON of the `--metadata` argument of a recorded bd call.
fn metadata_arg(args: &[String]) -> serde_json::Value {
    let mut index = None;
    for (position, arg) in args.iter().enumerate() {
        if arg == "--metadata" {
            index = Some(position + 1);
        }
    }
    match index.and_then(|i| args.get(i)) {
        Some(raw) => match serde_json::from_str(raw) {
            Ok(value) => value,
            Err(error) => panic!("--metadata is not valid JSON ({error}): {raw}"),
        },
        None => panic!("no --metadata argument in {args:?}"),
    }
}

#[test]
fn first_escalation_creates_ticket_with_fingerprint_metadata() {
    let root = temp_root();
    let open_other = ledger_record("wai-other", "open", "wai:issue-review:other.rs:1");
    write_ledger(root.path(), &open_other);
    let bd = recording_bd("wai-new1");
    let esc = escalation();

    let filing = escalate(root.path(), &esc, &bd).unwrap();

    assert_eq!(created_id(&filing), Some("wai-new1"));
    let calls = bd.calls.borrow();
    assert_eq!(calls.len(), 1);
    let args = &calls[0];
    assert_eq!(args.len(), 8);
    assert_eq!(args[0], "create");
    assert_eq!(
        &args[1..5][..],
        &[
            "--title".to_string(),
            esc.title.clone(),
            "--description".to_string(),
            "found in review\n\nALIGN-004".to_string(),
        ][..]
    );
    assert_eq!(&args[5], "--metadata");
    assert_eq!(&args[7], "--json");
    let metadata = metadata_arg(args);
    assert_eq!(metadata["lane"], "afk");
    assert_eq!(metadata["estimate_minutes"], 30);
    assert_eq!(
        metadata["fingerprint"],
        fingerprint("wai", "issue-review", "src/foo.rs:42")
    );
}

#[test]
fn duplicate_escalation_does_not_create_second_ticket() {
    let root = temp_root();
    let fp = fingerprint("wai", "issue-review", "src/foo.rs:42");
    write_ledger(root.path(), &ledger_record("wai-open1", "open", &fp));
    let bd = recording_bd("wai-new1");

    let filing = escalate(root.path(), &escalation(), &bd).unwrap();

    assert_eq!(noted_id(&filing), Some("wai-open1"));
    let calls = bd.calls.borrow();
    assert_eq!(calls.len(), 1);
    assert!(!calls.iter().any(|c| c[0] == "create"));
    assert_eq!(calls[0][0], "update");
    assert_eq!(calls[0][1], "wai-open1");
    assert_eq!(calls[0][2], "--append-notes");
    assert!(calls[0][3].contains("issue-review"));
    assert!(calls[0][3].contains("ALIGN-004: unhandled escalation"));
}

#[test]
fn closed_ticket_with_same_fingerprint_creates_new_ticket() {
    let root = temp_root();
    let fp = fingerprint("wai", "issue-review", "src/foo.rs:42");
    write_ledger(root.path(), &ledger_record("wai-done1", "closed", &fp));
    let bd = recording_bd("wai-new1");

    let filing = escalate(root.path(), &escalation(), &bd).unwrap();

    assert_eq!(created_id(&filing), Some("wai-new1"));
    assert_eq!(bd.calls.borrow()[0][0], "create");
}

#[test]
fn resolved_ticket_with_same_fingerprint_creates_new_ticket() {
    let root = temp_root();
    let fp = fingerprint("wai", "issue-review", "src/foo.rs:42");
    write_ledger(root.path(), &ledger_record("wai-done2", "resolved", &fp));
    let bd = recording_bd("wai-new1");

    let filing = escalate(root.path(), &escalation(), &bd).unwrap();

    assert_eq!(created_id(&filing), Some("wai-new1"));
    assert_eq!(bd.calls.borrow()[0][0], "create");
}

#[test]
fn fingerprint_normalization_is_stable_across_path_case_separator_variants() {
    let base = fingerprint("wai", "issue-review", "src/foo.rs:42");
    assert_eq!(fingerprint("wai", "issue-review", "SRC//FOO.rs:42"), base);
    assert_eq!(fingerprint("wai", "issue-review", "src\\foo.rs:42"), base);
    assert_eq!(fingerprint("WAI", "Issue-Review", " src/foo.rs:42 "), base);
    assert_ne!(fingerprint("wai", "issue-review", "src/bar.rs:42"), base);
}

#[test]
fn e2e_failure_carries_found_by_and_escaped_from_metadata() {
    let root = temp_root();
    write_ledger(root.path(), "");
    let bd = recording_bd("wai-e2e1");
    let mut esc = escalation();
    esc.kind = "e2e-failure".to_string();
    esc.location = "tests/login.spec.ts:17".to_string();
    esc.title = "e2e login regression".to_string();
    esc.body_pieces = vec!["login flow failed on main".to_string()];
    esc.found_by = Some("e2e".to_string());
    esc.escaped_from = Some("wai-esc9".to_string());

    let filing = escalate(root.path(), &esc, &bd).unwrap();

    assert_eq!(created_id(&filing), Some("wai-e2e1"));
    let calls = bd.calls.borrow();
    let metadata = metadata_arg(&calls[0]);
    assert_eq!(metadata["found_by"], "e2e");
    assert_eq!(metadata["escaped_from"], "wai-esc9");
    assert_eq!(
        metadata["fingerprint"],
        fingerprint("wai", "e2e-failure", "tests/login.spec.ts:17")
    );
}
