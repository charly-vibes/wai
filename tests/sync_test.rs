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

fn write_projections_yml(dir: &std::path::Path, content: &str) {
    let path = dir.join(".wai/resources/agent-config/.projections.yml");
    fs::write(path, content).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
}

// ── successful sync ───────────────────────────────────────────────────────────

#[test]
fn sync_projects_inline_source_to_target_file() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());

    let source_dir = tmp.path().join(".wai/resources/agent-config/docs");
    fs::create_dir_all(&source_dir).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(source_dir.join("guide.md"), "# Guide")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    write_projections_yml(
        tmp.path(),
        "projections:\n  - target: GUIDE.md\n    strategy: inline\n    sources: [docs]\n",
    );

    let out = wai_cmd(tmp.path())
        .args(["sync"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    assert!(
        tmp.path().join("GUIDE.md").exists(),
        "sync should create the projected target file"
    );
}

// ── resume breadcrumb for active pipeline runs (wai-xa8i.2) ─────────────────

/// Write a minimal pipeline TOML (with `[pipeline.metadata]`) into the
/// workspace's pipelines dir so pipeline status discovery can load it.
/// (Test-local copy of prime_test's helper — intentionally not shared.)
fn write_pipeline(dir: &std::path::Path, meta: (&str, &str), steps: &[(&str, &str)]) {
    let (name, when) = meta;
    let pipelines_dir = dir.join(".wai/resources/pipelines");
    fs::create_dir_all(&pipelines_dir).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    let mut toml = String::new();
    toml.push_str("[pipeline]\n");
    toml.push_str(&format!("name = \"{}\"\n", name));
    toml.push_str("description = \"pipeline for tests\"\n");
    toml.push_str("[pipeline.metadata]\n");
    toml.push_str(&format!("when = \"{}\"\n", when));
    for (id, prompt) in steps {
        toml.push_str("[[steps]]\n");
        toml.push_str(&format!("id = \"{}\"\n", id));
        toml.push_str(&format!("prompt = \"{}\"\n", prompt));
    }
    fs::write(pipelines_dir.join(format!("{name}.toml")), toml)
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
}

/// Write an active pipeline run state and point `.last-run` at it.
/// (Test-local copy of prime_test's helper — intentionally not shared.)
fn write_active_run(dir: &std::path::Path, pipeline: &str, current_step: usize) {
    let run_id = format!("{pipeline}-test-run");
    let runs_dir = dir.join(".wai/pipeline-runs");
    fs::create_dir_all(&runs_dir).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    let yml = format!(
        "run_id: {run_id}\npipeline: {pipeline}\ntopic: test topic\ncreated_at: '2026-07-29T00:00:00Z'\ncurrent_step: {current_step}\napprovals: {{}}\n"
    );
    fs::write(runs_dir.join(format!("{run_id}.yml")), yml)
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(dir.join(".wai/resources/pipelines/.last-run"), &run_id)
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
}

#[test]
fn sync_active_run_includes_resume_the_orchestration() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());

    let source_dir = tmp.path().join(".wai/resources/agent-config/docs");
    fs::create_dir_all(&source_dir).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(source_dir.join("guide.md"), "# Guide")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    write_projections_yml(
        tmp.path(),
        "projections:\n  - target: GUIDE.md\n    strategy: inline\n    sources: [docs]\n",
    );

    // Active mid-flight pipeline run: step 0 of 2.
    write_pipeline(
        tmp.path(),
        ("research-flow", "Use for research investigation"),
        &[("gather", "Gather {topic}"), ("synth", "Synth {topic}")],
    );
    write_active_run(tmp.path(), "research-flow", 0);

    let out = wai_cmd(tmp.path())
        .args(["sync"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.to_lowercase().contains("resume the orchestration"),
        "sync output should surface the resume-the-orchestration breadcrumb; got: {stdout}"
    );
}

// ── dry-run: no files written ─────────────────────────────────────────────────

#[test]
fn sync_dry_run_does_not_create_files() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());

    let source_dir = tmp.path().join(".wai/resources/agent-config/docs");
    fs::create_dir_all(&source_dir).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(source_dir.join("guide.md"), "# Guide")
        .unwrap_or_else(|e| panic!("unwrap failed: {e}"));

    write_projections_yml(
        tmp.path(),
        "projections:\n  - target: GUIDE.md\n    strategy: inline\n    sources: [docs]\n",
    );

    let out = wai_cmd(tmp.path())
        .args(["sync", "--dry-run"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    assert!(
        !tmp.path().join("GUIDE.md").exists(),
        "dry-run must not create any files"
    );
}

// ── empty workspace: sync is a no-op ─────────────────────────────────────────

#[test]
fn sync_empty_workspace_succeeds_without_projections() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());

    let out = wai_cmd(tmp.path())
        .args(["sync"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());
}

// ── claude-code builtin projection status (wai-ogtw / gh#21) ─────────────────

fn write_skill(dir: &std::path::Path, category: &str, action: &str) {
    let skill_dir = dir
        .join(".wai/resources/agent-config/skills")
        .join(category)
        .join(action);
    fs::create_dir_all(&skill_dir).unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    fs::write(
        skill_dir.join("SKILL.md"),
        format!(
            "---\nname: \"{category}/{action}\"\ndescription: \"{category} {action}\"\n---\n\nBody.\n"
        ),
    )
    .unwrap_or_else(|e| panic!("unwrap failed: {e}"));
}

fn claude_code_projections_yml(dir: &std::path::Path) {
    write_projections_yml(
        dir,
        "projections:\n  - target: claude-code\n    sources: [skills]\n",
    );
}

/// sync.rs colors status markers via owo-colors, which ignores NO_COLOR;
/// normalize before substring assertions.
fn plain(s: &str) -> String {
    s.split('\x1b')
        .enumerate()
        .map(|(i, seg)| {
            if i == 0 {
                seg.to_string()
            } else {
                seg.split_once('m')
                    .map(|(_, rest)| rest)
                    .unwrap_or("")
                    .to_string()
            }
        })
        .collect()
}

#[test]
fn claude_code_synced_fixture_doctor_and_status_agree() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());
    write_skill(tmp.path(), "issue", "gather");
    claude_code_projections_yml(tmp.path());

    // Produce the synced state via the real sync command.
    let out = wai_cmd(tmp.path())
        .args(["sync"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());
    assert!(
        tmp.path().join(".claude/commands/issue/gather.md").exists(),
        "sync should create the claude-code sentinel"
    );

    // sync --status reports synced.
    let out = wai_cmd(tmp.path())
        .args(["sync", "--status"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = plain(&String::from_utf8_lossy(&out.stdout));
    assert!(
        stdout.contains("[synced]"),
        "sync --status should report synced, got: {}",
        stdout
    );

    // Doctor agrees: the agent-config-sync check carries no unsynced finding
    // (pass entries render as "no issues found").
    let out = wai_cmd(tmp.path())
        .args(["doctor", "--json"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("Target not synced") && !stdout.contains("needs sync"),
        "doctor should not flag the synced claude-code projection, got: {}",
        stdout
    );
}

#[test]
fn claude_code_stale_fixture_doctor_and_status_agree() {
    let tmp = TempDir::new().unwrap_or_else(|e| panic!("unwrap failed: {e}"));
    init_workspace(tmp.path());
    write_skill(tmp.path(), "issue", "gather");
    claude_code_projections_yml(tmp.path());

    let out = wai_cmd(tmp.path())
        .args(["sync"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    assert!(out.status.success());

    // Touch the source so its mtime is newer than the projected copy.
    std::thread::sleep(std::time::Duration::from_millis(20));
    write_skill(tmp.path(), "issue", "gather");

    let out = wai_cmd(tmp.path())
        .args(["sync", "--status"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = plain(&String::from_utf8_lossy(&out.stdout));
    assert!(
        stdout.contains("[needs sync]"),
        "sync --status should report needs sync, got: {}",
        stdout
    );

    let out = wai_cmd(tmp.path())
        .args(["doctor", "--json"])
        .output()
        .unwrap_or_else(|e| panic!("command should run: {e}"));
    let stdout = plain(&String::from_utf8_lossy(&out.stdout));
    assert!(
        stdout.contains("Target not synced"),
        "doctor should flag the stale claude-code projection, got: {}",
        stdout
    );
}
