//! Purpose: high-risk change detection for the second-reviewer gate
//! (wai-vqd8.5, EGRP G6).
//! Responsibilities: classify the run's changed paths and artifact labels as
//! high-risk — path patterns from `.wai/resources/high-risk.toml`
//! (`[globs] patterns`, sane defaults when the file is absent) plus label
//! keywords — and list every trigger that fired so gate failures can name
//! it; resolve the run's changed paths with the same
//! `git diff --name-only HEAD` pattern as the skip ledger, degrading to
//! "not high-risk + note" when git is unavailable.
//! Rationale: correlated blind spots between author and a single reviewer
//! are the dominant miss mode, so high-risk diffs must face two independent
//! reviewers. Path+label triggers only — no diff-content heuristics — which
//! keeps the classification deterministic and cheap.

use std::path::Path;

/// Default path patterns: substring-matched case-insensitively against each
/// changed path. Overridden wholesale by `.wai/resources/high-risk.toml`.
const DEFAULT_PATTERNS: [&str; 7] = [
    "migrations/",
    "security/",
    "schema",
    "migration",
    "auth",
    "secret",
    "crypto",
];

/// Label keywords: an artifact label containing any of these (lowercased)
/// triggers high-risk classification.
const LABEL_TRIGGERS: [&str; 5] = [
    "security",
    "migration",
    "public-api",
    "concurrency",
    "design",
];

/// High-risk classification: `is_high` plus every trigger that fired, so
/// gate failures can name why the second reviewer is required.
#[derive(Debug, PartialEq)]
pub(crate) struct HighRisk {
    pub(crate) is_high: bool,
    pub(crate) triggered: Vec<String>,
}

/// TOML shape of `.wai/resources/high-risk.toml`.
#[derive(serde::Deserialize, Default)]
struct HighRiskConfig {
    #[serde(default)]
    globs: GlobSection,
}

/// `[globs]` section of the high-risk config.
#[derive(serde::Deserialize, Default)]
struct GlobSection {
    #[serde(default)]
    patterns: Vec<String>,
}

/// Classify a change as high-risk from its changed paths and labels. A
/// single trigger is enough; `triggered` lists every one that fired.
pub(crate) fn is_high_risk(
    project_root: &Path,
    changed_paths: &[String],
    labels: &[String],
) -> HighRisk {
    let patterns = config_patterns(project_root);
    let mut triggered = path_triggers(changed_paths, &patterns);
    triggered.extend(label_triggers(labels));
    triggered.dedup();
    HighRisk {
        is_high: !triggered.is_empty(),
        triggered,
    }
}

/// Changed files vs HEAD (the run's diff: one active run per worktree).
/// `None` = git unavailable or failed: the caller degrades (note printed
/// here, classification assumes a single reviewer, never blocks).
pub(crate) fn changed_paths(project_root: &Path) -> Option<Vec<String>> {
    let output = match std::process::Command::new("git")
        .args(["diff", "--name-only", "HEAD"])
        .current_dir(project_root)
        .output()
    {
        Ok(o) if o.status.success() => o,
        Ok(o) => {
            println!(
                "    note: high-risk detection DEGRADED — `git diff` failed ({}) in {}; \
                 risk classification assumes a single reviewer",
                String::from_utf8_lossy(&o.stderr).trim(),
                project_root.display()
            );
            return None;
        }
        Err(e) => {
            println!(
                "    note: high-risk detection DEGRADED — git unavailable ({e}); \
                 risk classification assumes a single reviewer"
            );
            return None;
        }
    };
    Some(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect(),
    )
}

/// Path patterns in force: `[globs] patterns` from the config file when it
/// parses to a non-empty list, else the built-in defaults. A missing file
/// is the normal case; a malformed one degrades to defaults with a note.
fn config_patterns(project_root: &Path) -> Vec<String> {
    let path = crate::config::resources_dir(project_root).join("high-risk.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return defaults();
    };
    match toml::from_str::<HighRiskConfig>(&text) {
        Ok(cfg) if !cfg.globs.patterns.is_empty() => cfg.globs.patterns,
        Ok(_) => defaults(),
        Err(e) => {
            println!(
                "    note: {} is malformed ({e}) — using default high-risk patterns",
                path.display()
            );
            defaults()
        }
    }
}

fn defaults() -> Vec<String> {
    DEFAULT_PATTERNS.iter().map(|s| s.to_string()).collect()
}

/// One entry per changed path matching any pattern (case-insensitive
/// substring, deterministic). The entry names the path AND the pattern.
fn path_triggers(changed_paths: &[String], patterns: &[String]) -> Vec<String> {
    let mut triggered = Vec::new();
    for path in changed_paths {
        let lowered = path.to_lowercase();
        if let Some(pattern) = patterns
            .iter()
            .find(|p| lowered.contains(&p.to_lowercase()))
        {
            triggered.push(format!("{path} (pattern '{pattern}')"));
        }
    }
    triggered
}

/// One entry per label containing a trigger keyword (case-insensitive).
fn label_triggers(labels: &[String]) -> Vec<String> {
    labels
        .iter()
        .filter(|label| {
            let lowered = label.to_lowercase();
            LABEL_TRIGGERS.iter().any(|t| lowered.contains(t))
        })
        .map(|label| format!("label:{label}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_paths_degrades_to_none_outside_a_git_repo() {
        let dir = tempfile::tempdir().unwrap();
        assert!(changed_paths(dir.path()).is_none());
    }
}
