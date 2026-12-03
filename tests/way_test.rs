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

#[test]
fn way_minimal_repo_reports_partial_adoption() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(tmp.path().join("README.md"), "# Test Project")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success());
    assert!(stdout.contains("ℹ"));
    assert!(stderr.contains("best practices adopted"));
}

#[test]
fn way_json_output_includes_checks_and_summary() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(tmp.path().join("README.md"), "# Test")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way", "--json"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    assert!(stdout.contains("\"checks\""));
    assert!(stdout.contains("\"summary\""));
    assert!(stdout.contains("\"recommendations\""));
}

#[test]
fn way_partial_repo_emits_fix_suggestions() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(tmp.path().join("README.md"), "# Test")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    assert!(stdout.contains("→"));
    assert!(stdout.contains("https://"));
}

#[test]
fn way_pretender_check_recommends_when_no_config() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(tmp.path().join("README.md"), "# Test")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way", "--json"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    assert!(stdout.contains("pretender"));
    assert!(stdout.contains("No pretender.toml"));
}

#[test]
fn way_pretender_check_passes_when_config_present() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(tmp.path().join("README.md"), "# Test")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(
        tmp.path().join("pretender.toml"),
        "[pretender]\nmode = \"tiered\"\n",
    )
    .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way", "--json"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    assert!(stdout.contains("pretender"));
    assert!(stdout.contains("pretender.toml detected"));
}

#[test]
fn way_testing_topic_prints_recommended_pbt_stack() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way", "testing"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    assert!(stdout.contains("Testing Guide"));
    // Hegel — Rust property-based testing (https://hegel.dev/)
    assert!(stdout.contains("Hegel"));
    assert!(stdout.contains("hegel.dev"));
    // Bombadil — UI property-based testing (https://github.com/antithesishq/bombadil)
    assert!(stdout.contains("Bombadil"));
    assert!(stdout.contains("antithesishq/bombadil"));
    // Kani — Rust model checking (https://model-checking.github.io/kani/)
    assert!(stdout.contains("Kani"));
    assert!(stdout.contains("model-checking.github.io/kani"));
}

#[test]
fn way_unknown_topic_error_lists_testing() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way", "nonexistent"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Available"));
    assert!(stderr.contains("testing"));
}

#[test]
fn way_code_quality_topic_prints_guide() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way", "code-quality"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    assert!(stdout.contains("Code Quality Guide"));
    assert!(stdout.contains("pretender"));
}

#[test]
fn way_unknown_topic_error_lists_typescript() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way", "nonexistent"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Available"));
    assert!(stderr.contains("typescript"));
}

#[test]
fn way_typescript_topic_prints_guide() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    let out = wai_cmd(tmp.path())
        .args(["way", "typescript"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    assert!(stdout.contains("TypeScript Guide"));
    // Typed rules first (gh#62)
    assert!(stdout.contains("no-floating-promises"));
    assert!(stdout.contains("switch-exhaustiveness-check"));
    assert!(stdout.contains("considerDefaultExhaustiveForUnions"));
    assert!(stdout.contains("no-unnecessary-condition"));
    // Conventions
    assert!(stdout.contains("declare var"));
    assert!(stdout.contains("noUncheckedIndexedAccess"));
    // Staged adoption — full strictTypeChecked tier deferred, not first step
    assert!(stdout.contains("Staged Adoption"));
    // Placeholders substituted
    assert!(!stdout.contains("{typescript_status}"));
}
