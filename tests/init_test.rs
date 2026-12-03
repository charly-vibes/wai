use assert_cmd::Command;
use std::fs;
use tempfile::TempDir;

#[allow(deprecated)]
fn wai_cmd(dir: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("wai").unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    cmd.current_dir(dir);
    cmd.env("NO_COLOR", "1");
    // Update notice off in tests: existing assertions expect quiet stderr and
    // must not depend on real ~/.cache state (wai-r3p0 tidy).
    cmd.env("GENESIS_NO_UPDATE_CHECK", "1");
    cmd
}

// ── fresh workspace initialization ───────────────────────────────────────────

#[test]
fn init_creates_wai_directory_structure() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["init", "--name", "my-ws"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    assert!(tmp.path().join(".wai/projects").is_dir());
    assert!(tmp.path().join(".wai/areas").is_dir());
    assert!(tmp.path().join(".wai/resources").is_dir());
    assert!(tmp.path().join(".wai/archives").is_dir());

    let config = fs::read_to_string(tmp.path().join(".wai/config.toml"))
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    assert!(
        config.contains("my-ws"),
        "config.toml should contain workspace name"
    );
}

// ── re-init behavior ──────────────────────────────────────────────────────────

#[test]
fn init_reinit_warns_already_initialized() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["init", "--name", "my-ws"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    let out = wai_cmd(tmp.path())
        .args(["init", "--name", "my-ws"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    assert!(stdout.contains("already initialized"));
}

// ── corrupt config on re-init (evallerina-00n) ────────────────────────────────

/// Re-init must not hand a hint-blind agent a green envelope when
/// .wai/config.toml exists but is unparseable: init fails with an error
/// envelope whose remediation points at `wai doctor` (repair is doctor's
/// channel; init never silently overwrites the config).
#[test]
fn init_reinit_with_corrupt_config_fails_pointing_at_doctor() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    wai_cmd(tmp.path())
        .args(["init", "--name", "my-ws"])
        .assert()
        .success();
    fs::write(tmp.path().join(".wai/config.toml"), "not valid toml = [[[")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["--json", "init", "--name", "my-ws"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let payload: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("error envelope is JSON: {e}"));

    assert_eq!(payload["ok"], false, "corrupt config must not be ok:true");
    assert!(!out.status.success(), "error envelope must exit nonzero");
    let rendered = serde_json::to_string(&payload).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    assert!(
        rendered.contains("wai doctor"),
        "remediation should point at `wai doctor`, got: {rendered}"
    );
    // The corrupt file is untouched — no silent overwrite.
    let config = fs::read_to_string(tmp.path().join(".wai/config.toml"))
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    assert_eq!(config, "not valid toml = [[[", "init must not overwrite");
}

// ── re-init with --name persists the new name ────────────────────────────────

/// `wai init --name X` on an already-initialized workspace must persist X in
/// .wai/config.toml instead of silently ignoring it.
#[test]
fn init_reinit_with_name_persists_new_name() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    wai_cmd(tmp.path())
        .args(["init", "--name", "old-ws"])
        .assert()
        .success();

    wai_cmd(tmp.path())
        .args(["init", "--name", "renamed-ws"])
        .assert()
        .success();

    let config = fs::read_to_string(tmp.path().join(".wai/config.toml"))
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    assert!(
        config.contains("renamed-ws"),
        "re-init --name should persist the new name, got: {config}"
    );
    assert!(
        !config.contains("old-ws"),
        "old name should be replaced, got: {config}"
    );
}

// ── --no-commit skips the auto git commit ────────────────────────────────────

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .unwrap_or_else(|e| panic!("git should run: {e}"));
    assert!(out.status.success(), "git {args:?} should succeed");
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn init_no_commit_skips_auto_git_commit() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    git(tmp.path(), &["init"]);
    wai_cmd(tmp.path())
        .args(["init", "--name", "my-ws", "--no-commit"])
        .assert()
        .success();

    let count = git(tmp.path(), &["rev-list", "--all", "--count"]);
    assert_eq!(
        count.trim(),
        "0",
        "--no-commit must leave no commits, got: {count}"
    );
}

#[test]
fn init_default_still_auto_commits() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    git(tmp.path(), &["init"]);
    wai_cmd(tmp.path())
        .args(["init", "--name", "my-ws"])
        .assert()
        .success();

    let log = git(tmp.path(), &["log", "--oneline"]);
    assert!(
        log.contains("chore: init wai workspace"),
        "default init should auto-commit, got: {log}"
    );
}

// ── non-default flag: --json ──────────────────────────────────────────────────

#[test]
fn init_json_flag_emits_structured_output() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["--json", "init", "--name", "my-ws", "--yes"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8_lossy(&out);
    let payload: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    // Wrapped in genesis envelope
    assert_eq!(payload["ok"], true, "envelope should have ok=true");
    assert_eq!(
        payload["data"]["already_initialized"], false,
        "fresh init should report already_initialized: false"
    );
    assert_eq!(
        payload["data"]["project_name"], "my-ws",
        "JSON should include the workspace name"
    );
}
