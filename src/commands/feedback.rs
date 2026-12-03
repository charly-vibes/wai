//! `wai feedback` — file a well-contexted issue against wai's upstream repo.
//!
//! wai is the reference implementation of the agent-issue-reporting feature.
//! The redactor, context-bundle serializer, error-scratch, and `gh` invocation
//! with fallback ladder all live in [`genesis::feedback`]; this command is the
//! thin surface that gathers inputs, wires them through genesis, and reports
//! the result.
//!
//! See `openspec/changes/add-feedback-subcommand` for the full design.

use miette::{IntoDiagnostic, Result};
use std::path::Path;

use crate::cli::FeedbackKind;
use crate::output::print_envelope;

/// The target repository (`owner/repo`) for filed feedback.
///
/// Derived from `Cargo.toml`'s `repository` field at build time. We hardcode
/// the canonical host/path form rather than parsing the URL at runtime so the
/// dry-run `gh` line is stable and dependency-free.
const TARGET_REPO: &str = "charly-vibes/wai";

/// The tool name used for error-scratch and context-gathering.
const TOOL_NAME: &str = "wai";

/// CLI surface for `wai feedback` (clap derive).
#[derive(Debug, Clone, clap::Args)]
pub struct FeedbackArgs {
    /// Kind of feedback to file.
    #[arg(value_enum)]
    pub kind: Option<FeedbackKind>,

    /// Issue title.
    ///
    /// Required unless --from-last-error is used (which derives a title).
    #[arg(short, long)]
    pub title: Option<String>,

    /// Issue body (markdown). Defaults to the error message with --from-last-error.
    #[arg(long)]
    pub body: Option<String>,

    /// Build the report from the most recent error-scratch entry.
    #[arg(long = "from-last-error")]
    pub from_last_error: bool,

    /// Print the title/body/labels + exact `gh` line and exit 0.
    #[arg(long)]
    pub dry_run: bool,

    /// Open a prefilled browser URL instead of using `gh`.
    #[arg(long)]
    pub web: bool,

    /// Emit a JSON envelope.
    #[arg(long)]
    pub json: bool,

    /// Skip interactive prompts (e.g. kind selection).
    #[arg(short = 'y', long)]
    pub yes: bool,

    /// Omit the environment context bundle from the issue body.
    #[arg(long)]
    pub no_context: bool,

    /// Reduce the git remote to host/path in the context bundle (default: on).
    #[arg(
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        default_missing_value = "true",
        default_value = "true",
    )]
    pub redact_remote: bool,
}

/// Run the `wai feedback` command.
pub fn run(args: FeedbackArgs) -> Result<()> {
    // 1. Resolve the kind (interactive prompt when omitted and not --yes/--json).
    let kind = match args.kind {
        Some(k) => k,
        None => match prompt_kind(args.yes, args.json) {
            Some(k) => k,
            None => {
                miette::bail!(
                    "kind is required (one of: bug, friction, docs-gap, aix-gap, idea). \
                     Re-run with an explicit kind, or use --from-last-error."
                );
            }
        },
    };

    // 2. Resolve title + body, optionally from the last error scratch.
    let (title, body, last_error) = resolve_content(&args)?;

    // 3. Build the issue body: user body + optional context bundle.
    let cwd = std::env::current_dir().into_diagnostic()?;
    let full_body = build_body(&args, &body, &last_error, &cwd, kind);

    // 4. Redact the body (secrets, env values, home paths; reduce git remote).
    let home_dir = dirs::home_dir();
    let git_remote = genesis::feedback::context::gather_context(
        TOOL_NAME,
        env!("CARGO_PKG_VERSION"),
        None,
        None,
        None,
        &cwd,
    )
    .git_remote;
    // Pre-pass: reduce any credential-bearing URL embedded in the body text
    // (e.g. an agent pasting `https://<pat>@github.com/...`). genesis's redactor
    // only reduces the *configured* remote, so we scan the body for arbitrary
    // `scheme://<creds>@host` URLs and reduce each one. This is the wai-side
    // enhancement destined for donation back to genesis::feedback::redactor.
    let body_pre = reduce_embedded_remotes(&full_body);
    let redacted_body = genesis::feedback::redactor::redact(
        &body_pre,
        home_dir.as_deref(),
        if args.redact_remote {
            git_remote.as_deref()
        } else {
            None
        },
    );

    let labels: Vec<&str> = kind.labels().to_vec();

    // 5. --dry-run: print title/body/labels + exact gh line, exit 0.
    if args.dry_run {
        return dry_run(&title, &redacted_body, &labels);
    }

    // 6. Live path: delegate to genesis::feedback::gh (with fallback ladder).
    live_file(&title, &redacted_body, &labels, &args)
}

// ── content resolution ────────────────────────────────────────────────

/// Resolve the issue title and body, optionally seeded from the last error
/// scratch entry when `--from-last-error` is set.
fn resolve_content(
    args: &FeedbackArgs,
) -> Result<(
    String,
    String,
    Option<genesis::feedback::scratch::ErrorRecord>,
)> {
    let last_error = if args.from_last_error {
        genesis::feedback::scratch::read_last_error(TOOL_NAME)
    } else {
        None
    };

    if args.from_last_error && last_error.is_none() {
        miette::bail!(
            "no recent error found in the scratch. Run a wai command that fails first, \
             then re-run `wai feedback bug --from-last-error`."
        );
    }

    let title = match (&args.title, &last_error) {
        (Some(t), _) => t.clone(),
        (None, Some(rec)) => format!("[{}] {} (exit {})", rec.kind, rec.argv.join(" "), rec.exit),
        (None, None) => {
            miette::bail!(
                "--title is required (or use --from-last-error to derive one from the last error)"
            );
        }
    };

    let body = match (&args.body, &last_error) {
        (Some(b), _) => b.clone(),
        (None, Some(rec)) => render_error_body(rec),
        (None, None) => String::new(),
    };

    Ok((title, body, last_error))
}

/// Render the `--from-last-error` body from a scratch record: repro bullets
/// plus the captured error message (when one was persisted).
fn render_error_body(rec: &genesis::feedback::scratch::ErrorRecord) -> String {
    let mut s = "**Reproduced from the last error.**\n\n".to_string();
    s.push_str(&format!("- command: `{}`\n", rec.argv.join(" ")));
    s.push_str(&format!("- exit code: {}\n", rec.exit));
    s.push_str(&format!("- kind: {}\n", rec.kind));
    if let Some(footer) = &rec.footer {
        s.push_str(&format!("- suggestion footer: {}\n", footer));
    }
    if let Some(message) = &rec.message {
        s.push_str("\nError message:\n\n");
        s.push_str(message);
        s.push('\n');
    }
    s
}

/// Build the full issue body: the user/error body followed by the environment
/// context bundle (unless `--no-context`).
fn build_body(
    args: &FeedbackArgs,
    body: &str,
    last_error: &Option<genesis::feedback::scratch::ErrorRecord>,
    cwd: &Path,
    kind: FeedbackKind,
) -> String {
    let mut out = String::new();
    out.push_str(&format!("## {}\n\n", kind.as_word()));
    if !body.is_empty() {
        out.push_str(body);
        out.push_str("\n\n");
    }

    if !args.no_context {
        let (command, exit_code, footer) = match last_error {
            Some(rec) => (Some(rec.argv.join(" ")), Some(rec.exit), rec.footer.clone()),
            None => (None, None, None),
        };
        let bundle = genesis::feedback::context::gather_context(
            TOOL_NAME,
            env!("CARGO_PKG_VERSION"),
            command,
            exit_code,
            footer,
            cwd,
        );
        out.push_str(&genesis::feedback::context::format_context_bundle(&bundle));
    }

    out
}

// ── dry-run ───────────────────────────────────────────────────────────

/// Print the title, body, labels, and the exact `gh` line; exit 0.
fn dry_run(title: &str, body: &str, labels: &[&str]) -> Result<()> {
    println!("title: {}", title);
    println!("labels: {}", labels.join(", "));
    println!();
    println!("body:");
    println!("{}", body);
    println!();
    println!("{}", gh_line(title, labels));
    Ok(())
}

/// The exact `gh issue create` invocation that would be run.
///
/// Body is piped via stdin (`--body-file -`). Title and labels are
/// single-quoted with embedded quotes escaped POSIX-style.
fn gh_line(title: &str, labels: &[&str]) -> String {
    let mut parts = vec![
        "gh issue create".to_string(),
        format!("--repo {}", TARGET_REPO),
        format!("--title {}", shell_quote(title)),
    ];
    for label in labels {
        parts.push(format!("--label {}", shell_quote(label)));
    }
    parts.push("--body-file -".to_string());
    parts.join(" ")
}

/// Reduce any credential-bearing URL embedded in `text` to host/path.
///
/// Matches `scheme://<credentials>@<host>...` and replaces each occurrence
/// with the reduced form produced by [`genesis::feedback::redactor::reduce_git_remote_url`].
/// This catches PATs that an agent pastes into the body even when they differ
/// from the repo's configured git remote.
fn reduce_embedded_remotes(text: &str) -> String {
    let re = regex::Regex::new(r"(?i)https?://[^\s/@]+@[^\s]+").expect("valid regex");
    re.replace_all(text, |caps: &regex::Captures| {
        genesis::feedback::redactor::reduce_git_remote_url(&caps[0])
    })
    .to_string()
}

/// Single-quote a string for shell display, escaping embedded single quotes.
fn shell_quote(s: &str) -> String {
    let escaped = s.replace('\'', "'\\''");
    format!("'{}'", escaped)
}

// ── live filing ───────────────────────────────────────────────────────

/// File the issue via genesis::feedback::gh (or a prefilled URL with --web).
fn live_file(title: &str, body: &str, labels: &[&str], args: &FeedbackArgs) -> Result<()> {
    let mut opts = genesis::feedback::gh::CreateIssueOptions::new(TARGET_REPO, title, body);
    opts.labels = labels.iter().map(|s| s.to_string()).collect();
    opts.dry_run = false;

    if args.web {
        // --web: don't invoke gh; print the prefilled URL.
        let url = build_prefilled_url(TARGET_REPO, title, body, labels);
        println!("Open this URL to file your feedback:");
        println!("{}", url);
        return Ok(());
    }

    report_create_result(genesis::feedback::gh::create_issue(&opts), args)
}

/// Render the gh filing outcome: JSON envelope in json mode, human text
/// otherwise. The Err arm keeps the fallback ladder's actionable message.
fn report_create_result(
    result: Result<genesis::feedback::gh::GhResult, String>,
    args: &FeedbackArgs,
) -> Result<()> {
    match result {
        Ok(genesis::feedback::gh::GhResult::Created { url, number }) => emit_feedback_result(
            serde_json::json!({
                "filed": true,
                "url": url,
                "number": number,
                "repo": TARGET_REPO,
            }),
            || println!("Filed issue #{}: {}", number, url),
            args,
        ),
        Ok(genesis::feedback::gh::GhResult::FallbackUrl(url)) => emit_feedback_result(
            serde_json::json!({
                "filed": false,
                "fallback": "url",
                "url": url,
                "repo": TARGET_REPO,
            }),
            || {
                println!("Could not file via gh. Open this URL instead:");
                println!("{}", url);
            },
            args,
        ),
        Ok(genesis::feedback::gh::GhResult::LocalFile(path)) => emit_feedback_result(
            serde_json::json!({
                "filed": false,
                "fallback": "local_file",
                "path": path.to_string_lossy(),
                "repo": TARGET_REPO,
            }),
            || {
                println!(
                    "Network unavailable. Report written to:\n  {}",
                    path.display()
                );
                println!("Retry later with `gh issue create` once you're back online.");
            },
            args,
        ),
        Err(message) => report_create_error(message, args),
    }
}

/// The fallback ladder already produced an actionable message (install hint,
/// auth hint, prefilled URL, etc.).
fn report_create_error(message: String, args: &FeedbackArgs) -> Result<()> {
    emit_feedback_result(
        serde_json::json!({
            "filed": false,
            "fallback": "error",
            "message": message,
            "repo": TARGET_REPO,
        }),
        || (),
        args,
    )
    .and(Err(
        miette::Report::msg(message).wrap_err("feedback filing failed")
    ))
}

/// Print a feedback-filing outcome: JSON envelope in json mode, human text
/// otherwise (the `human` closure performs the human-mode rendering).
fn emit_feedback_result(
    payload: serde_json::Value,
    human: impl FnOnce(),
    args: &FeedbackArgs,
) -> Result<()> {
    if args.json {
        print_envelope(genesis::envelope::EnvelopeKind::Ok, payload, vec![], vec![])?;
    } else {
        human();
    }
    Ok(())
}

/// Build a prefilled GitHub issue URL (mirrors genesis's private helper, kept
/// here so --web works without depending on a private genesis function).
fn build_prefilled_url(repo: &str, title: &str, body: &str, labels: &[&str]) -> String {
    format!(
        "https://github.com/{}/issues/new?title={}&body={}&labels={}",
        repo,
        urlencode(title),
        urlencode(body),
        urlencode(&labels.join(",")),
    )
}

fn urlencode(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
            ' ' => "+".to_string(),
            _ => format!("%{:02X}", c as u8),
        })
        .collect()
}

// ── kind prompt ───────────────────────────────────────────────────────

/// Prompt the user to pick a feedback kind. Returns `None` if prompting is
/// skipped (non-interactive / json) and no kind was supplied.
fn prompt_kind(yes: bool, json: bool) -> Option<FeedbackKind> {
    if yes || json || !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        // Non-interactive: default to Bug rather than blocking.
        return Some(FeedbackKind::Bug);
    }
    use cliclack::select;
    let choice = select("What kind of feedback?")
        .item(
            FeedbackKind::Bug,
            "bug",
            "A defect: crash, hang, or wrong output",
        )
        .item(
            FeedbackKind::Friction,
            "friction",
            "A usability or workflow papercut",
        )
        .item(
            FeedbackKind::DocsGap,
            "docs-gap",
            "Missing, stale, or misleading docs",
        )
        .item(
            FeedbackKind::AixGap,
            "aix-gap",
            "A gap in agent-instructions (managed blocks, AGENTS.md)",
        )
        .item(FeedbackKind::Idea, "idea", "A feature idea or enhancement")
        .interact()
        .ok()?;
    Some(choice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gh_line_targets_wai_upstream_and_reads_body_from_stdin() {
        let line = gh_line("crash on init", &["bug", "feedback"]);
        assert!(line.starts_with("gh issue create --repo charly-vibes/wai"));
        assert!(line.contains("--title 'crash on init'"));
        assert!(line.contains("--label 'bug' --label 'feedback'"));
        assert!(line.ends_with("--body-file -"));
    }

    #[test]
    fn gh_line_escapes_embedded_single_quotes() {
        let line = gh_line("it's broken", &["bug"]);
        assert!(line.contains("--title 'it'\\''s broken'"));
    }

    #[test]
    fn feedback_kind_labels_always_include_feedback() {
        for k in [
            FeedbackKind::Bug,
            FeedbackKind::Friction,
            FeedbackKind::DocsGap,
            FeedbackKind::AixGap,
            FeedbackKind::Idea,
        ] {
            let labels = k.labels();
            assert!(
                labels.contains(&"feedback"),
                "kind {:?} missing feedback label",
                k
            );
        }
    }

    #[test]
    fn redactor_strips_pat_from_remote_url() {
        let pat_url = "https://ghp_SECRET1234567890@github.com/charly-vibes/wai.git";
        // Direct genesis redactor on the configured remote:
        let redacted = genesis::feedback::redactor::redact(pat_url, None, Some(pat_url));
        assert!(!redacted.contains("ghp_SECRET"));
        assert!(redacted.contains("github.com/charly-vibes/wai"));
    }

    #[test]
    fn reduce_embedded_remotes_strips_pat_in_body_text() {
        let body =
            "remote was: https://ghp_SECRET1234567890@github.com/charly-vibes/wai.git and more"
                .to_string();
        let reduced = reduce_embedded_remotes(&body);
        assert!(!reduced.contains("ghp_SECRET"));
        assert!(reduced.contains("github.com/charly-vibes/wai"));
        assert!(reduced.contains(" and more"));
    }

    #[test]
    #[serial_test::serial]
    fn from_last_error_persists_message_and_renders_it_into_body() {
        // Temp workspace: redirect the error-scratch into a fresh cache dir so
        // the test never touches the user's real `~/.cache/wai/errors.jsonl`.
        let cache = tempfile::tempdir().unwrap();
        // SAFETY: test setup; serialized via #[serial_test::serial] below.
        unsafe { std::env::set_var("XDG_CACHE_HOME", cache.path()) };

        // Force a command failure the way `handle_command_error` does: persist
        // the scratch record with the captured message.
        let message = "wai init failed: no .projections.yml found".to_string();
        genesis::feedback::scratch::write_scratch_best_effort(
            TOOL_NAME,
            &genesis::feedback::scratch::ErrorRecord {
                ts: genesis::feedback::scratch::now_iso(),
                argv: vec!["wai".to_string(), "init".to_string()],
                exit: 1,
                footer: None,
                kind: "error".to_string(),
                message: Some(message.clone()),
            },
        );

        let rec = genesis::feedback::scratch::read_last_error(TOOL_NAME)
            .expect("scratch should hold the just-written record");
        assert_eq!(rec.message.as_deref(), Some(message.as_str()));

        let args = FeedbackArgs {
            kind: Some(FeedbackKind::Bug),
            title: None,
            body: None,
            from_last_error: true,
            dry_run: true,
            web: false,
            json: false,
            yes: true,
            no_context: true,
            redact_remote: true,
        };
        let (title, body, last_error) = resolve_content(&args).unwrap();
        assert!(title.contains("init"), "title should mention argv: {title}");
        assert!(
            body.contains("Error message:"),
            "body should label the error message section: {body}"
        );
        assert!(
            body.contains(&message),
            "body should contain the persisted message: {body}"
        );
        let full_body = build_body(&args, &body, &last_error, cache.path(), FeedbackKind::Bug);
        assert!(
            full_body.contains(&message),
            "full body should keep the persisted message: {full_body}"
        );

        // SAFETY: restore after serialized test; see above.
        unsafe { std::env::remove_var("XDG_CACHE_HOME") };
    }

    #[test]
    fn render_error_body_omits_message_section_when_scratch_has_none() {
        let rec = genesis::feedback::scratch::ErrorRecord {
            ts: "2026-12-03T00:00:00Z".to_string(),
            argv: vec!["wai".to_string(), "why".to_string()],
            exit: 1,
            footer: Some("try --json".to_string()),
            kind: "error".to_string(),
            message: None,
        };
        let body = render_error_body(&rec);
        assert!(body.contains("suggestion footer: try --json"));
        assert!(
            !body.contains("Error message:"),
            "body must omit the message section when none was persisted: {body}"
        );
    }
}
