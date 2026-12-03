#![allow(unused_assignments)]

use clap::Parser;
use miette::Result;

mod cli;
mod commands;
mod config;
mod context;
mod detailed_agents;
mod error;
pub mod freshness;
mod guided_flows;
mod help;
mod json;
mod llm;
pub mod managed_block;
pub mod matrix;
pub mod openspec;
mod output;
pub mod pipeline_spawn;
pub mod pipeline_wait;
pub mod plugin;
mod reflect_block;
mod state;
mod sync_core;
mod tutorial;
#[allow(dead_code)]
mod workflows;
mod workspace;

use cli::Cli;
use context::{CliContext, set_context};
use output::print_json_line;

fn main() -> Result<()> {
    init_miette_hook();

    // Handle --version --json before clap processes it (clap's built-in --version
    // doesn't participate in the global --json flag)
    if genesis::cli::maybe_print_version_json("wai", cli::VERSION) {
        return Ok(());
    }

    let args: Vec<String> = std::env::args().collect();

    if let Some(output) = help::try_render_help(&args) {
        print!("{}", output);
        return Ok(());
    }

    let cli = Cli::parse();
    set_context(CliContext {
        json: cli.format.json,
        no_input: cli.no_input,
        yes: cli.yes,
        safe: cli.safe,
        verbose: cli.verbose.raw_count(),
        quiet: cli.verbose.quiet,
    });
    let mut guide = cli::build_guide();
    guide.set_verbosity(cli.verbose.verbosity());
    let argv: Vec<String> = std::env::args().collect();
    match commands::run(cli, &guide) {
        Ok(_) => {
            maybe_notify_update();
            Ok(())
        }
        Err(err) => handle_command_error(err, &argv),
    }
}

/// Install the miette diagnostic renderer (best-effort — never fatal).
fn init_miette_hook() {
    miette::set_hook(Box::new(|_| {
        Box::new(
            miette::MietteHandlerOpts::new()
                .terminal_links(true)
                .unicode(true)
                .context_lines(2)
                .build(),
        )
    }))
    .ok();
}

/// Handle a command error: persist the error scratch (so `wai feedback
/// --from-last-error` can rebuild a well-contexted issue), render the error
/// in the active output mode, and offer the feedback subcommand when the
/// error carries no self-healing help. Never shadows the real error.
fn handle_command_error(err: miette::Report, argv: &[String]) -> Result<()> {
    let footer = err.help().map(|h| h.to_string());
    genesis::feedback::scratch::write_scratch_best_effort(
        "wai",
        &genesis::feedback::scratch::ErrorRecord {
            ts: scratch_timestamp(),
            argv: argv.to_vec(),
            exit: 1,
            footer,
            kind: "error".to_string(),
            // Raw here by convention: the body-level `redactor::redact` pass
            // in `wai feedback` redacts whatever gets rendered from the
            // scratch (same treatment as `footer`), so persisting unredacted
            // keeps `--from-last-error` diagnosable post-hoc.
            message: Some(err.to_string()),
        },
    );

    let context = context::current_context();
    if context.json {
        print_json_error(&err);
    } else if err.help().is_none() {
        // Footer hook: when the error carries no self-healing help, offer
        // the feedback subcommand so the user can file the issue.
        eprintln!("Feedback: wai feedback bug --from-last-error");
    }
    Err(err)
}

/// Emit a JSON error envelope for a failed command.
fn print_json_error(err: &miette::Report) {
    use genesis::envelope::{Envelope, ErrorResult, RemediationEntry};
    let err_result = ErrorResult::new(
        "E000",
        &err.to_string(),
        None,
        None,
        None,
        vec![],
        vec![RemediationEntry {
            command: "wai doctor".into(),
            description: "run workspace health check".into(),
        }],
    )
    .expect("remediation must be non-empty");
    let _ = print_json_line(&Envelope::error(
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_VERSION"),
        err_result,
        vec![],
    ));
}

/// Best-effort update notice (genesis-2ex): check crates.io for a newer `wai`
/// release and print one line to stderr AFTER command output. Fail-silent by
/// contract — `check` never panics and skips on CI / GENESIS_NO_UPDATE_CHECK.
fn maybe_notify_update() {
    if let Some(info) =
        genesis::update_check::check(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
    {
        eprintln!("{}", genesis::update_check::notice(&info));
    }
}

/// Generate an ISO 8601 UTC timestamp without pulling in chrono at the call site.
fn scratch_timestamp() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let days = secs / 86400;
    let time_secs = secs % 86400;
    let hours = time_secs / 3600;
    let minutes = (time_secs % 3600) / 60;
    let seconds = time_secs % 60;

    let mut y = 1970i64;
    let mut remaining = days as i64;
    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if remaining < days_in_year {
            break;
        }
        remaining -= days_in_year;
        y += 1;
    }
    let month_days = if is_leap(y) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };
    let mut m = 1;
    for &md in &month_days {
        if remaining < md {
            break;
        }
        remaining -= md;
        m += 1;
    }
    let d = remaining + 1;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y, m, d, hours, minutes, seconds
    )
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}
