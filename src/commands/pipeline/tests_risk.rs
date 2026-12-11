//! Unit tests for high-risk change detection (wai-vqd8.5, EGRP G6):
//! path-pattern triggers per class, label triggers, config override, and
//! the benign default.

use crate::commands::pipeline::orchestration::{changed_paths, is_high_risk};
use std::path::Path;

fn risk(
    root: &Path,
    paths: &[&str],
    labels: &[&str],
) -> crate::commands::pipeline::orchestration::HighRisk {
    let paths: Vec<String> = paths.iter().map(|s| s.to_string()).collect();
    let labels: Vec<String> = labels.iter().map(|s| s.to_string()).collect();
    is_high_risk(root, &paths, &labels)
}

#[test]
fn migration_path_triggers_high_risk() {
    let r = risk(
        Path::new("/nonexistent"),
        &["src/db/migrations/002_add.sql"],
        &[],
    );
    assert!(r.is_high);
    assert!(
        r.triggered.iter().any(|t| t.contains("migrations/")),
        "got: {:?}",
        r.triggered
    );
}

#[test]
fn security_path_triggers_high_risk() {
    let r = risk(Path::new("/nonexistent"), &["src/security/mod.rs"], &[]);
    assert!(r.is_high);
    assert!(r.triggered.iter().any(|t| t.contains("security")));
}

#[test]
fn schema_path_triggers_high_risk() {
    let r = risk(
        Path::new("/nonexistent"),
        &["crates/app/src/schema.rs"],
        &[],
    );
    assert!(r.is_high);
    assert!(r.triggered.iter().any(|t| t.contains("schema")));
}

#[test]
fn auth_path_triggers_high_risk() {
    let r = risk(Path::new("/nonexistent"), &["src/auth/login.rs"], &[]);
    assert!(r.is_high);
    assert!(r.triggered.iter().any(|t| t.contains("auth")));
}

#[test]
fn secret_path_triggers_high_risk() {
    let r = risk(Path::new("/nonexistent"), &["config/secrets.yaml"], &[]);
    assert!(r.is_high);
    assert!(r.triggered.iter().any(|t| t.contains("secret")));
}

#[test]
fn crypto_path_triggers_high_risk() {
    let r = risk(Path::new("/nonexistent"), &["src/crypto/aes.rs"], &[]);
    assert!(r.is_high);
    assert!(r.triggered.iter().any(|t| t.contains("crypto")));
}

#[test]
fn security_label_triggers_high_risk() {
    let r = risk(Path::new("/nonexistent"), &["src/main.rs"], &["security"]);
    assert!(r.is_high);
    assert!(r.triggered.iter().any(|t| t.contains("label:security")));
}

#[test]
fn label_keyword_substring_triggers() {
    for label in [
        "public-api",
        "concurrency",
        "design",
        "migration-fix",
        "SECURITY",
    ] {
        let r = risk(Path::new("/nonexistent"), &["src/main.rs"], &[label]);
        assert!(r.is_high, "label {label} must trigger");
    }
}

#[test]
fn benign_change_is_not_high_risk() {
    let r = risk(
        Path::new("/nonexistent"),
        &["src/main.rs", "src/cli/args.rs", "tests/gates_test.rs"],
        &["bug", "ui"],
    );
    assert!(!r.is_high);
    assert!(r.triggered.is_empty());
}

#[test]
fn multiple_triggers_are_all_listed() {
    let r = risk(
        Path::new("/nonexistent"),
        &["migrations/001.sql", "src/auth/login.rs"],
        &["design"],
    );
    assert!(r.is_high);
    assert!(r.triggered.len() >= 3, "got: {:?}", r.triggered);
}

#[test]
fn config_overrides_default_patterns() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = dir.path().join(".wai/resources");
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::write(
        cfg.join("high-risk.toml"),
        "[globs]\npatterns = [\"vendor/\"]\n",
    )
    .unwrap();
    let risky = risk(dir.path(), &["vendor/lib/impl.c"], &[]);
    assert!(risky.is_high && risky.triggered.iter().any(|t| t.contains("vendor/")));
    let benign = risk(dir.path(), &["src/db/migrations/001.sql"], &[]);
    assert!(
        !benign.is_high,
        "overrides replace defaults: {:?}",
        benign.triggered
    );
}

#[test]
fn malformed_config_falls_back_to_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = dir.path().join(".wai/resources");
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::write(cfg.join("high-risk.toml"), "[globs\nnot toml {{{").unwrap();
    let r = risk(dir.path(), &["migrations/001.sql"], &[]);
    assert!(r.is_high);
}

#[test]
fn changed_paths_degrades_outside_git_repo() {
    let dir = tempfile::tempdir().unwrap();
    assert!(changed_paths(dir.path()).is_none());
}
