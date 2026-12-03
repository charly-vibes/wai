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

fn init_workspace(dir: &std::path::Path) {
    let out = wai_cmd(dir)
        .args(["init", "--name", "test-ws"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());
}

// ── project creation ──────────────────────────────────────────────────────────

#[test]
fn new_project_creates_directory_structure() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());

    let out = wai_cmd(tmp.path())
        .args(["new", "project", "my-app"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    let proj = tmp.path().join(".wai/projects/my-app");
    assert!(proj.join("research").is_dir());
    assert!(proj.join("plans").is_dir());
    assert!(proj.join("handoffs").is_dir());

    let state =
        fs::read_to_string(proj.join(".state")).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    assert!(
        state.contains("current: research"),
        "new project should start in research phase"
    );

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(".wai/projects/my-app"),
        "success output should include the resolved project path, got: {stderr}"
    );
}

// ── area creation (non-project item type) ─────────────────────────────────────

#[test]
fn new_area_creates_area_directory() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());

    let out = wai_cmd(tmp.path())
        .args(["new", "area", "dev-standards"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    assert!(
        tmp.path().join(".wai/areas/dev-standards").is_dir(),
        "area directory should be created under .wai/areas/"
    );
}

// ── duplicate creation ────────────────────────────────────────────────────────

#[test]
fn new_project_duplicate_fails_with_diagnostic() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());

    let out = wai_cmd(tmp.path())
        .args(["new", "project", "my-app"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    let out = wai_cmd(tmp.path())
        .args(["new", "project", "my-app"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(stderr.contains("already exists"));
}
