//! Suite: `wai agents-doc` — the guide contract for ddl's progressive agent docs.
//!
//! `ddl agents sync` captures `wai agents-doc` output verbatim, version-matched
//! (DDL-5e98.2.7): markdown on stdout, exit 0, one leading `trigger:` line that
//! becomes the guide index line, and exactly one `<!-- always -->` …
//! `<!-- /always -->` section that is copied into the root agent block. These
//! tests pin that shape and the always-on rules (stop-and-ask /
//! push-authorization). The guide is static, so no workspace init is needed.

mod common;

use common::*;
use tempfile::TempDir;

/// Run `wai agents-doc` in an uninitialized directory and return stdout,
/// asserting the exit-0 half of the contract.
fn agents_doc_stdout() -> String {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    let out = wai_cmd(tmp.path())
        .args(["agents-doc"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(
        out.status.success(),
        "agents-doc should exit 0, got {:?}; stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn agents_doc_exits_zero_and_opens_with_a_trigger_line() {
    let stdout = agents_doc_stdout();
    let first = stdout.lines().next().expect("guide is not empty");
    assert!(
        first.starts_with("trigger: ") && first.trim().len() > "trigger: ".len(),
        "guide must open with a non-empty trigger line, got: {first:?}"
    );
}

#[test]
fn agents_doc_has_exactly_one_always_section() {
    let stdout = agents_doc_stdout();
    assert_eq!(
        stdout.matches("<!-- always -->").count(),
        1,
        "exactly one always opener"
    );
    assert_eq!(
        stdout.matches("<!-- /always -->").count(),
        1,
        "exactly one always closer"
    );
    let open = stdout.find("<!-- always -->").expect("opener present");
    let close = stdout.find("<!-- /always -->").expect("closer present");
    assert!(close > open, "the always section closes after it opens");
}

#[test]
fn agents_doc_always_carries_the_per_session_rules() {
    let stdout = agents_doc_stdout();
    let open = stdout.find("<!-- always -->").expect("opener present");
    let close = stdout.find("<!-- /always -->").expect("closer present");
    let always = &stdout[open..close];
    let bullets: Vec<&str> = always.lines().filter(|l| l.starts_with("- ")).collect();
    assert!(
        (1..=6).contains(&bullets.len()),
        "always section holds 1–6 bullet rules, got {bullets:?}"
    );
    assert!(
        stdout.contains("TDD and Tidy First"),
        "the always rules require TDD and Tidy First"
    );
    assert!(
        stdout.contains("wai pipeline current --json"),
        "the always rules require a pipeline check before edits"
    );
}

#[test]
fn agents_doc_orients_on_wai_usage() {
    let stdout = agents_doc_stdout();
    assert!(
        stdout.contains("wai status"),
        "orientation names `wai status`"
    );
    assert!(
        stdout.contains(".wai/AGENTS.md"),
        "orientation points at the detailed reference"
    );
    assert!(
        stdout.contains("wai close"),
        "orientation covers session close"
    );
}
