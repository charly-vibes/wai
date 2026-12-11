//! Purpose: skip-ledger procedural gate (wai-vqd8.24, EGRP G2 / FM-09).
//! Responsibilities: detect skip-test markers ADDED in the run's working-tree
//! diff (vs HEAD) across Rust/Python/JS/TS/Julia, require every added marker
//! to carry `ticket:<existing-bd-id> until:<YYYY-MM-DD>` on its line or
//! within the 3 following added lines, and fail naming file:line on missing
//! annotations, unknown ticket ids, or expired dates.
//! Rationale: coverage erodes silently via skips (nayra webkit→firefox skip
//! spread); this makes each skip an explicit, expiring, ticketed decision
//! with no human-approval path. Git being unavailable degrades the gate to a
//! printed note and an empty failure list — a gate never blocks on missing
//! tooling.

use crate::commands::pipeline::PipelineStep;
use std::path::Path;

/// One added skip marker found in the diff.
struct AddedSkip {
    file: String,
    line: u32,
    kinds: Vec<&'static str>,
    /// The marker line + the 3 following added lines (annotation window).
    window: Vec<String>,
}

/// Skip-ledger gate failures (empty = pass, possibly after a degraded-mode
/// note): every added skip marker must be annotated with an existing ticket
/// id and an unexpired `until:` date. The working-tree diff IS the run's
/// diff (one active run per worktree).
pub(super) fn skip_ledger_failures(step: &PipelineStep, project_root: &Path) -> Vec<String> {
    let Some(files) = changed_files(project_root) else {
        return Vec::new();
    };
    let ledger = bead_ledger(project_root);
    let mut skips = Vec::new();
    for file in files {
        skips.extend(added_skips(&file, &added_lines(project_root, &file)));
    }
    let annotated = skips
        .iter()
        .filter(|s| annotation_error(s, &ledger).is_none())
        .count();
    println!(
        "    skip-ledger (step '{}'): found {} added skip marker(s), {} annotated",
        step.id,
        skips.len(),
        annotated
    );
    skips
        .iter()
        .filter_map(|s| annotation_error(s, &ledger).map(|e| format!("{}:{} {e}", s.file, s.line)))
        .collect()
}

/// Changed files vs HEAD, filtered to skip-marker languages. `None` = git
/// unavailable or failed: the gate degrades (note, no block).
fn changed_files(project_root: &Path) -> Option<Vec<String>> {
    let output = match std::process::Command::new("git")
        .args(["diff", "--name-only", "HEAD"])
        .current_dir(project_root)
        .output()
    {
        Ok(o) if o.status.success() => o,
        Ok(o) => {
            println!(
                "    note: skip-ledger gate DEGRADED — `git diff` failed ({}) in {}; \
                 skips are NOT checked this run",
                String::from_utf8_lossy(&o.stderr).trim(),
                project_root.display()
            );
            return None;
        }
        Err(e) => {
            println!(
                "    note: skip-ledger gate DEGRADED — git unavailable ({e}); \
                 skips are NOT checked this run"
            );
            return None;
        }
    };
    let names = String::from_utf8_lossy(&output.stdout);
    Some(
        names
            .lines()
            .filter(|f| is_skip_language(f))
            .map(str::to_string)
            .collect(),
    )
}

/// Whether the file's language carries skip markers we track.
fn is_skip_language(file: &str) -> bool {
    matches!(
        file.rsplit('.').next(),
        Some("rs")
            | Some("py")
            | Some("js")
            | Some("ts")
            | Some("jsx")
            | Some("tsx")
            | Some("mjs")
            | Some("jl")
    )
}

/// Added lines of the file's diff as `(file line number, text)`, parsed from
/// `git diff -U0 HEAD -- <file>` hunk headers.
fn added_lines(project_root: &Path, file: &str) -> Vec<(u32, String)> {
    let mut added = Vec::new();
    let Ok(output) = std::process::Command::new("git")
        .args(["diff", "-U0", "HEAD", "--", file])
        .current_dir(project_root)
        .output()
    else {
        return added;
    };
    let diff = String::from_utf8_lossy(&output.stdout);
    let mut current_line = 0u32;
    for l in diff.lines() {
        if let Some(start) = hunk_new_start(l) {
            current_line = start;
        } else if l.starts_with("+++") || l.starts_with("---") {
            // file headers, not content
        } else if let Some(text) = l.strip_prefix('+') {
            added.push((current_line, text.to_string()));
            current_line += 1;
        } else if l.starts_with('-') {
            // deleted line: does not advance the new-file line counter
        } else if !l.starts_with('\\') {
            current_line += 1;
        }
    }
    added
}

/// New-file start line of a unified-diff hunk header (`@@ -a,b +c,d @@`).
fn hunk_new_start(line: &str) -> Option<u32> {
    let rest = line.strip_prefix("@@ ")?;
    let plus = rest.split_once('+')?.1;
    let num: String = plus.chars().take_while(|c| c.is_ascii_digit()).collect();
    num.parse().ok()
}

/// Marker kinds present on one source line. Order matters: the skipif token
/// contains the skip token, so it is matched first.
fn marker_kinds(line: &str, file: &str) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    let ext = file.rsplit('.').next().unwrap_or("");
    let has = |t: &str| line.contains(t);
    if ext == "py" {
        if has("@pytest.mark.skipif") {
            kinds.push("pytest.skipif");
        } else if has("@pytest.mark.skip") {
            kinds.push("pytest.skip");
        }
        if has("@pytest.mark.xfail") {
            kinds.push("pytest.xfail");
        }
    } else if ext == "rs" && has("#[ignore") {
        kinds.push("rust.ignore");
    } else if matches!(ext, "js" | "ts" | "jsx" | "tsx" | "mjs")
        && (has(".skip(") || has("xit(") || has("xdescribe("))
    {
        kinds.push("jest.skip");
    } else if ext == "jl" && (has("@test_skip") || has("@test_broken")) {
        kinds.push("julia.test_skip");
    }
    kinds
}

/// Added skip markers within one file's added lines; each carries its
/// annotation window (the marker line + the 3 following added lines).
fn added_skips(file: &str, added: &[(u32, String)]) -> Vec<AddedSkip> {
    added
        .iter()
        .enumerate()
        .filter_map(|(idx, (line, text))| {
            let kinds = marker_kinds(text, file);
            (!kinds.is_empty()).then(|| AddedSkip {
                file: file.to_string(),
                line: *line,
                window: added[idx..=(idx + 3).min(added.len() - 1)]
                    .iter()
                    .map(|(_, t)| t.clone())
                    .collect(),
                kinds,
            })
        })
        .collect()
}

/// Annotation error for one added skip: its window must carry
/// `ticket:<id> until:<YYYY-MM-DD>` with an id present in the beads ledger
/// and a date not in the past. A missing token IS the failure — an
/// unannotated skip is a gate failure, never treated as annotated.
fn annotation_error(skip: &AddedSkip, ledger: &str) -> Option<String> {
    let joined = skip.window.join(" ");
    let kinds = skip.kinds.join("+");
    let Some(ticket) = token_after(&joined, "ticket:") else {
        return Some(format!(
            "added {kinds} skip carries no `ticket:<existing-bd-id> \
             until:<YYYY-MM-DD>` annotation"
        ));
    };
    let Some(until) = token_after(&joined, "until:") else {
        return Some(format!(
            "added {kinds} skip: `ticket:{ticket}` lacks an `until:<YYYY-MM-DD>` date"
        ));
    };
    if !ledger.contains(&format!("\"id\":\"{ticket}\"")) {
        return Some(format!(
            "added {kinds} skip: ticket '{ticket}' not found in .beads/issues.jsonl"
        ));
    }
    let Ok(date) = chrono::NaiveDate::parse_from_str(&until, "%Y-%m-%d") else {
        return Some(format!(
            "added {kinds} skip: until:'{until}' is not YYYY-MM-DD"
        ));
    };
    if date < chrono::Utc::now().date_naive() {
        return Some(format!(
            "added {kinds} skip: annotation expired on {date} — remove the skip or \
             extend `until:` with a re-reviewed ticket"
        ));
    }
    None
}

/// The token following `prefix` (id / date chars), if present.
fn token_after(text: &str, prefix: &str) -> Option<String> {
    let start = text.find(prefix)? + prefix.len();
    let token: String = text[start..]
        .chars()
        .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    (!token.is_empty()).then_some(token)
}

/// Contents of `.beads/issues.jsonl` (cheap read, no bd subprocess); empty
/// when the file is missing, so every ticket id then counts as unknown.
pub(super) fn bead_ledger(project_root: &Path) -> String {
    std::fs::read_to_string(project_root.join(".beads/issues.jsonl")).unwrap_or_default()
}
