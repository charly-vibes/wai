//! Leaf subcommand enums split out of `crate::cli` to keep files below
//! pretender's file_lines threshold. Re-exported from `crate::cli`.

use clap::{Args, Subcommand};

#[derive(Subcommand)]
pub enum NewCommands {
    /// Create a new project
    Project {
        /// Project name
        name: String,

        /// Project template
        #[arg(short, long)]
        template: Option<String>,
    },

    /// Create a new area
    Area {
        /// Area name
        name: String,
    },

    /// Create a new resource
    Resource {
        /// Resource name
        name: String,
    },
}

#[derive(Subcommand)]
pub enum AddCommands {
    /// Add research notes
    Research {
        /// Research content
        content: Option<String>,

        /// Import from file
        #[arg(short, long)]
        file: Option<String>,

        /// Associate with a project
        #[arg(short, long)]
        project: Option<String>,

        /// Add tags
        #[arg(short, long)]
        tags: Option<String>,

        /// Link to a bead/issue ID (adds bead field to frontmatter)
        #[arg(long)]
        bead: Option<String>,

        /// Path to an artifact this corrects (creates an addendum)
        #[arg(long)]
        corrects: Option<String>,

        /// Comma-separated repo-relative paths this artifact tracks for freshness
        #[arg(long)]
        tracks: Option<String>,
    },

    /// Add a plan document
    Plan {
        /// Plan content
        content: Option<String>,

        /// Import from file
        #[arg(short, long)]
        file: Option<String>,

        /// Associate with a project
        #[arg(short, long)]
        project: Option<String>,

        /// Comma-separated tags written as YAML frontmatter
        #[arg(short, long)]
        tags: Option<String>,

        /// Path to an artifact this corrects (creates an addendum)
        #[arg(long)]
        corrects: Option<String>,

        /// Comma-separated repo-relative paths this artifact tracks for freshness
        #[arg(long)]
        tracks: Option<String>,
    },

    /// Add a design document
    Design {
        /// Design content
        content: Option<String>,

        /// Import from file
        #[arg(short, long)]
        file: Option<String>,

        /// Associate with a project
        #[arg(short, long)]
        project: Option<String>,

        /// Comma-separated tags written as YAML frontmatter
        #[arg(short, long)]
        tags: Option<String>,

        /// Path to an artifact this corrects (creates an addendum)
        #[arg(long)]
        corrects: Option<String>,

        /// Comma-separated repo-relative paths this artifact tracks for freshness
        #[arg(long)]
        tracks: Option<String>,
    },

    /// Add a review artifact for an existing artifact
    Review {
        /// Review content
        content: Option<String>,

        /// Import from file
        #[arg(short, long)]
        file: Option<String>,

        /// Associate with a project
        #[arg(short, long)]
        project: Option<String>,

        /// Comma-separated tags written as YAML frontmatter
        #[arg(short, long)]
        tags: Option<String>,

        /// Target artifact filename this review covers (required)
        #[arg(long)]
        reviews: String,

        /// Review verdict: pass, fail, or needs-work
        #[arg(long)]
        verdict: Option<String>,

        /// Severity counts as comma-separated level:count pairs (e.g. critical:0,high:1,medium:3,low:2)
        #[arg(long)]
        severity: Option<String>,

        /// Skill that produced this review (informational only)
        #[arg(long)]
        produced_by: Option<String>,

        /// Path to an artifact this corrects (creates an addendum)
        #[arg(long)]
        corrects: Option<String>,
    },

    /// Scaffold a new agent skill file
    ///
    /// Skill names may be flat ("my-skill") or hierarchical ("category/action").
    /// Only one '/' separator is allowed; each segment must be lowercase
    /// letters, digits, and hyphens (no leading/trailing hyphens).
    ///
    /// Built-in templates: gather, create, tdd, rule-of-5, ubiquitous-language
    Skill {
        /// Skill name (e.g. "my-skill" or "issue/gather")
        name: String,

        /// Start from a built-in template.
        ///
        /// Valid templates:
        ///   gather    — research stub: wai search, codebase exploration, wai add research
        ///   create    — creation stub: retrieve plan, bd create items, wire dependencies
        ///   tdd       — TDD stub: RED/GREEN/REFACTOR loop with cargo test and commits
        ///   rule-of-5 — review stub: 5 passes with convergence check and APPROVED/NEEDS_CHANGES/NEEDS_HUMAN verdict
        ///   ubiquitous-language — terminology curation stub: read the root index first, then update only relevant context files
        #[arg(long, value_name = "TEMPLATE")]
        template: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum ResourceCommands {
    /// Add a resource (skill, rule, context)
    #[command(subcommand)]
    Add(ResourceAddCommands),

    /// List resources
    #[command(subcommand)]
    List(ResourceListCommands),

    /// Import resources from a directory or archive
    #[command(subcommand)]
    Import(ResourceImportCommands),

    /// Install a skill globally or from another repository
    ///
    /// EXAMPLES
    ///   wai resource install issue/gather --global
    ///     Copies the skill from the current project into ~/.wai/resources/skills/
    ///
    ///   wai resource install issue/gather --from-repo ../other-project
    ///     Copies the skill from another repository into the current project's skills directory
    Install(ResourceInstallArgs),

    /// Export skills to a tar.gz archive for sharing
    ///
    /// EXAMPLES
    ///   wai resource export issue/gather impl/run --output skills.tar.gz
    Export(ResourceExportArgs),
}

#[derive(Subcommand)]
pub enum ResourceAddCommands {
    /// Add a skill
    ///
    /// Skill names may be flat ("my-skill") or hierarchical ("category/action").
    /// Only one '/' separator is allowed; each segment must be lowercase
    /// letters, digits, and hyphens (no leading/trailing hyphens).
    ///
    /// Built-in templates: gather, create, tdd, rule-of-5, ubiquitous-language
    Skill {
        /// Skill name (e.g. "my-skill" or "issue/gather")
        name: String,

        /// Start from a built-in template.
        ///
        /// Valid templates:
        ///   gather    — research stub: wai search, codebase exploration, wai add research
        ///   create    — creation stub: retrieve plan, bd create items, wire dependencies
        ///   tdd       — TDD stub: RED/GREEN/REFACTOR loop with cargo test and commits
        ///   rule-of-5 — review stub: 5 passes with convergence check and APPROVED/NEEDS_CHANGES/NEEDS_HUMAN verdict
        ///   ubiquitous-language — terminology curation stub: read the root index first, then update only relevant context files
        #[arg(long, value_name = "TEMPLATE")]
        template: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum ResourceListCommands {
    /// List all skills
    Skills {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum ResourceImportCommands {
    /// Import skills from a directory
    Skills {
        /// Path to import skills from
        #[arg(long)]
        from: Option<String>,
    },

    /// Import skills from a tar.gz archive
    ///
    /// EXAMPLES
    ///   wai resource import archive skills.tar.gz
    ///   wai resource import archive skills.tar.gz --yes
    Archive {
        /// Path to the tar.gz archive to import
        file: String,

        /// Overwrite existing skills without prompting
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Args)]
pub struct ResourceInstallArgs {
    /// Skill name to install (e.g. "my-skill" or "issue/gather")
    pub skill: String,

    /// Install skill globally to ~/.wai/resources/skills/
    ///
    /// Copies the skill from the current project's skills directory into the
    /// global library, making it available in all projects.
    #[arg(long, conflicts_with = "from_repo")]
    pub global: bool,

    /// Copy skill from another repository into the current project
    ///
    /// Reads from <PATH>/.wai/resources/agent-config/skills/<skill>/SKILL.md
    #[arg(long, value_name = "PATH", conflicts_with = "global")]
    pub from_repo: Option<String>,
}

#[derive(Args)]
pub struct ResourceExportArgs {
    /// Skill names to export (e.g. "issue/gather" "impl/run")
    #[arg(value_name = "SKILL", required = true)]
    pub skills: Vec<String>,

    /// Output archive file path (e.g. skills.tar.gz)
    #[arg(long, value_name = "FILE")]
    pub output: String,
}

#[derive(Subcommand)]
pub enum PipelineCommands {
    /// Start a new TOML pipeline run
    ///
    /// Loads a TOML pipeline definition, generates a unique run ID, writes run
    /// state to `.wai/pipeline-runs/<run-id>.yml`, records the run ID in
    /// `.wai/resources/pipelines/.last-run`, then prints an env export line
    /// and the first step prompt. Steps declaring an approval gate print a
    /// human checkpoint hint after the prompt.
    ///
    /// EXAMPLES
    ///   wai pipeline start feature --topic=auth-refactor
    ///   wai pipeline start review --topic="my feature"
    ///
    /// ENVIRONMENT
    ///   Sets WAI_PIPELINE_RUN in your shell when you run the printed export line.
    ///   `wai add` picks up the run ID automatically from `.wai/resources/pipelines/.last-run`.
    Start {
        /// Name of the pipeline to start (must be a .toml file in .wai/resources/pipelines/)
        name: String,

        /// Topic to use for {topic} substitution in step prompts
        #[arg(long)]
        topic: Option<String>,

        /// Coordinate a beads epic: discover ready children via `bd ready
        /// --json` (parent filter) and create a parent run for them
        #[arg(long = "epic", value_name = "EPIC_ID")]
        epic: Option<String>,
    },

    /// Show status for the active pipeline run
    ///
    /// Resolves the active run from `WAI_PIPELINE_RUN` or the `.last-run`
    /// pointer file and prints the current step. With `--json`, emits
    /// machine-readable active-run context for agent integrations.
    Status,

    /// List all pipelines
    List,

    /// Scaffold a new TOML pipeline definition
    ///
    /// Creates `.wai/resources/pipelines/<name>.toml` with a minimal two-step
    /// template, or a built-in template. See `wai pipeline --help -v` for the
    /// current built-in template list. Edit the prompts, then start a run with:
    ///   wai pipeline start <name> --topic=<your-topic>
    ///
    /// EXAMPLES
    ///   wai pipeline init my-workflow
    ///   wai pipeline init tdd-ro5
    ///   wai pipeline init epic-orchestrator
    Init {
        /// Name for the new pipeline (creates <name>.toml)
        name: String,
    },

    /// Advance to the next step in the active pipeline run
    ///
    /// Resolves the active run from `WAI_PIPELINE_RUN` env var, falling back
    /// to the `.last-run` pointer file. Marks the current step complete,
    /// increments `current_step`, persists run state, then prints the next
    /// step prompt or a completion block with a `wai close` suggestion.
    ///
    /// EXAMPLES
    ///   wai pipeline next
    ///
    /// ENVIRONMENT
    ///   WAI_PIPELINE_RUN  When set, identifies the active run. Falls back to
    ///                     `.wai/resources/pipelines/.last-run` when not set.
    Next,

    /// Reprint the current step prompt (for session recovery after /clear)
    ///
    /// Resolves the active run from `WAI_PIPELINE_RUN` env var, falling back
    /// to the `.last-run` pointer file. Loads run state and pipeline
    /// definition, then reprints the current step prompt WITHOUT advancing
    /// the step counter. Pure read-only operation.
    ///
    /// Use this after a `/clear` or terminal loss to recover the current
    /// step context without losing your place.
    ///
    /// EXAMPLES
    ///   wai pipeline current
    ///
    /// ENVIRONMENT
    ///   WAI_PIPELINE_RUN  When set, identifies the active run. Falls back to
    ///                     `.wai/resources/pipelines/.last-run` when not set.
    Current {
        /// Output machine-readable JSON for the active run
        #[arg(long)]
        json: bool,
    },

    /// List and rank available TOML pipelines, optionally by keyword match
    ///
    /// Scans `.wai/resources/pipelines/` for `.toml` files. If a description
    /// is provided, ranks pipelines by keyword overlap (case-insensitive word
    /// matching against pipeline name and description). Ties are broken
    /// alphabetically. An empty string is treated as absent (no scoring).
    ///
    /// EXAMPLES
    ///   wai pipeline suggest
    ///   wai pipeline suggest "auth login flow"
    ///   wai pipeline suggest "database migration"
    Suggest {
        /// Optional description to filter/rank pipelines by keyword overlap
        description: Option<String>,
    },

    /// Record human approval for the current pipeline step
    ///
    /// Sets an approval timestamp in the run state. Required by steps that
    /// declare an approval gate. Approval is invalidated if new artifacts
    /// are created for the step after approval.
    ///
    /// EXAMPLES
    ///   wai pipeline approve
    Approve,

    /// Quarantine abandoned mid-flight runs (stale-run GC)
    ///
    /// Scans `.wai/pipeline-runs/` for mid-flight runs whose state-file mtime
    /// exceeds the stale threshold (`pipeline.staleDays` in config.toml,
    /// default 14). Default is a dry run listing candidates; `--yes` moves
    /// each to `pipeline-runs/stale/<run>.<timestamp>.yml` (moved, never
    /// deleted) and drops a pointer that references a quarantined run.
    ///
    /// EXAMPLES
    ///   wai pipeline gc
    ///   wai pipeline gc --yes
    Gc {
        /// Execute the quarantine (default: dry run)
        #[arg(long)]
        yes: bool,
    },

    /// Verify the tool environment of the current directory before a spawn
    ///
    /// Run this inside a freshly created worktree BEFORE spawning a subagent
    /// into it (epic-orchestrator spawn step). Checks every tool in one pass
    /// and fails fast with an actionable fix message naming the missing
    /// tool. No installs, no network calls.
    ///
    /// Checks: lefthook executable (pre-commit hooks would fail mid-run),
    /// `bd list` exits 0 (beads state readable), testaruda executable (test
    /// selection available for `just test`).
    ///
    /// EXAMPLES
    ///   wai pipeline preflight
    Preflight,

    /// Wait for a PR's checks to reach a terminal state (canonical blocking
    /// wait primitive, ticket wai-63h9)
    ///
    /// Blocks until the PR's checks reach a terminal state using gh's own
    /// watch mode — no poll loop is written by the agent or by wai. Emits
    /// exactly ONE summary line naming the PR, the terminal state, and the
    /// check counts, then exits: 0 on pass (including zero-checks PRs),
    /// nonzero on check failure or timeout exhaustion. On timeout, a single
    /// re-query reports the last observed state so the agent never re-polls
    /// to reconstruct it. Default budget: 30 minutes.
    ///
    /// EXAMPLES
    ///   wai pipeline wait 123
    ///   wai pipeline wait 123 --timeout 45
    Wait {
        /// PR number (or branch name) to wait on
        #[arg(value_name = "PR")]
        pr: String,

        /// Max minutes to wait before reporting timeout
        #[arg(long, value_name = "MINUTES", default_value_t = 30)]
        timeout: u64,
    },

    /// Spawn a named, resumable pi subagent in the background (canonical
    /// spawn wrapper, ticket wai-tdnv)
    ///
    /// Launches `pi -p -n <name> <prompt>` detached (returns immediately)
    /// under a wall-clock budget enforced by the `timeout` binary, with
    /// output streamed to `.wai/pipeline-runs/spawns/<name>.log` and a
    /// checkpoint file `.wai/pipeline-runs/spawns/<name>.json` recording
    /// session, pid, log path, prompt, budget, and start time. Probe progress
    /// with `wai pipeline spawn-status`; resume an interrupted-but-healthy
    /// spawn with `wai pipeline spawn-resume <name>` (canon invariants 2, 6,
    /// 7, 8). Manual `pi -p ... &` incantations are a violation.
    ///
    /// EXAMPLES
    ///   wai pipeline spawn "subagent:wt-y:implement" "$(cat brief.md)"
    ///   wai pipeline spawn "subagent:wt-y:implement" "fix the flake" --budget 20
    ///   wai pipeline spawn-status
    ///   wai pipeline spawn-resume "subagent:wt-y:implement"
    Spawn {
        /// pi session name for the spawn (also the checkpoint/log basename)
        #[arg(value_name = "NAME")]
        name: String,

        /// Prompt/brief text handed to the subagent
        #[arg(value_name = "PROMPT")]
        prompt: String,

        /// Wall-clock budget in minutes (enforced by the `timeout` wrapper)
        #[arg(long, value_name = "MINUTES", default_value_t = 30)]
        budget: u64,

        /// Lane label recorded in the spawn checkpoint (e.g. edit, test,
        /// review). Gates like `require_distinct_tester` (wai-2how) verify
        /// lane separation from this stamp; a checkpoint without a lane
        /// cannot prove editor≠tester and is rejected by such gates.
        #[arg(long, value_name = "LANE")]
        lane: Option<String>,

        /// Model pattern passed to the pi backend via `--model` (e.g.
        /// provider/model-id). Omitted = backend default; the pattern is
        /// stamped verbatim into the spawn checkpoint (wai-vqd8.27).
        #[arg(long, value_name = "PATTERN")]
        model: Option<String>,
    },

    /// Classify checkpointed spawns: running / exited / budget-exhausted
    ///
    /// Reads `.wai/pipeline-runs/spawns/*.json` (one name, or all), checks
    /// pid liveness, and prints exactly one line per spawn: state + log path,
    /// with a log-tail probe line for exited spawns. Never opens session
    /// JSONLs — one command answers what is running, done or stuck, where is
    /// the log.
    ///
    /// EXAMPLES
    ///   wai pipeline spawn-status
    ///   wai pipeline spawn-status "subagent:wt-y:implement"
    SpawnStatus {
        /// Restrict the probe to one spawn by session name
        #[arg(value_name = "NAME")]
        name: Option<String>,
    },

    /// Resume an interrupted-but-healthy spawn against its named session
    ///
    /// Verifies the checkpoint exists, then launches `pi -c -p -n
    /// "<name>-resume"` detached with a fresh checkpoint and budget. Never
    /// re-prompts the full brief (canon invariant 6: recovery-from-scratch
    /// re-ran 30–60 min of finished work in October 2026). A wedged spawn is
    /// NOT a resume candidate — retry as a new named session with a `-retry`
    /// suffix instead.
    ///
    /// EXAMPLES
    ///   wai pipeline spawn-resume "subagent:wt-y:implement"
    ///   wai pipeline spawn-resume "subagent:wt-y:implement" "continue step 3"
    SpawnResume {
        /// Session name of the checkpointed spawn to resume
        #[arg(value_name = "NAME")]
        name: String,

        /// Optional continuation prompt appended to the resume invocation
        #[arg(value_name = "FOLLOWUP")]
        followup: Option<String>,
    },

    /// Roll for a review canary and prepare the reviewer's input COPY
    ///
    /// Decides at random (probability --p, unpredictable — no seed an agent
    /// can read) whether this review carries a seeded defect (wai-vqd8.6,
    /// EGRP G8). On injection it writes a COPY of the diff at
    /// `<diff path>.canary-copy` with one canary applied, records the
    /// injection at `.wai/pipeline-runs/canaries/<spawn-name>.json`, and
    /// prints the copy path for the reviewer brief. The working tree and
    /// commits NEVER contain the canary — hand the reviewer only the copy.
    /// The verify step's `canary_check` gate fails META on a missed canary.
    ///
    /// EXAMPLES
    ///   wai pipeline canary-prepare --diff /tmp/run.diff
    ///   wai pipeline canary-prepare --diff /tmp/run.diff --p 0.05
    ///   wai pipeline canary-prepare --diff /tmp/run.diff --name "subagent:t:review"
    CanaryPrepare {
        /// Path of the diff file the reviewer will receive
        #[arg(long, value_name = "PATH")]
        diff: String,

        /// Injection probability in [0, 1] (default 1/20)
        #[arg(long, value_name = "P", default_value_t = crate::commands::pipeline::DEFAULT_P)]
        p: f64,

        /// Spawn name for the canary record (defaults to the diff file stem)
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
    },

    /// Read the Arbiter metrics store: escape rate per (repo × lane) with
    /// human-found share and unknown-provenance buckets, recall per
    /// reviewer_model, and META rate per model and per (repo × lane) — every
    /// figure with its sample size (EGRP G8, wai-vqd8.28).
    ///
    /// Aggregates are a pure fold over the git-tracked, hash-chained event
    /// store at `.wai/metrics/events.jsonl`; nothing is persisted by this
    /// read, and an absent or empty store yields zeroed aggregates (exit 0).
    /// The JSON shape is the stable contract for the autonomy-level
    /// evaluator and the quality-ledger step.
    ///
    /// EXAMPLES
    ///   wai pipeline metrics
    ///   wai pipeline metrics --json
    ///   wai pipeline metrics --json --window 100
    Metrics {
        /// Machine-readable aggregates (stable contract shape)
        #[arg(long)]
        json: bool,

        /// Window for the escape rate: last N ticket outcomes (default 50)
        #[arg(long, value_name = "N")]
        window: Option<usize>,
    },

    /// Refresh the metrics store from evidence sources (no event content is
    /// ever accepted on the CLI — agents cannot append raw metrics)
    ///
    /// Reads the beads export (`.beads/issues.jsonl`) and records escape
    /// observations attributed via `escaped_from` → the closed ticket's
    /// (repo × lane), unknown and missing provenance included (wai-vqd8.8),
    /// plus confirmed downgrades from the severity-audit sidecar ledgers
    /// (wai-vqd8.17). Idempotent per evidence item: re-running against
    /// unchanged sources writes nothing new.
    ///
    /// EXAMPLES
    ///   wai pipeline metrics-refresh
    MetricsRefresh,

    /// Show detailed pipeline definition with steps and gate configuration
    ///
    /// Displays the pipeline name, description, metadata (when, skills),
    /// step list with gate summary per step, and oracle directory path.
    ///
    /// EXAMPLES
    ///   wai pipeline show scientific-research
    Show {
        /// Pipeline name to display
        name: String,
    },

    /// Show gate requirements and live status for a pipeline step
    ///
    /// With an active run (and no arguments), shows live status for the
    /// current step. Without an active run, the pipeline name is required
    /// and --step selects the step to display.
    ///
    /// EXAMPLES
    ///   wai pipeline gates
    ///   wai pipeline gates scientific-research --step=generate
    Gates {
        /// Pipeline name (required if no active run)
        name: Option<String>,

        /// Step ID to display gates for
        #[arg(long)]
        step: Option<String>,
    },

    /// Evaluate all gates for the current step without advancing
    ///
    /// Runs structural, procedural, oracle, and approval gate checks
    /// and reports per-tier status. Does NOT advance the step.
    /// Use --oracle to run a single oracle against all applicable artifacts.
    ///
    /// EXAMPLES
    ///   wai pipeline check
    ///   wai pipeline check --oracle=dimensional-analysis
    Check {
        /// Run only this oracle against all applicable artifacts
        #[arg(long)]
        oracle: Option<String>,
    },

    /// Validate pipeline TOML definitions for correctness
    ///
    /// Checks TOML structure, gate configuration, oracle paths, and metadata.
    /// Validates a specific pipeline by name, or all pipelines if no name given.
    ///
    /// EXAMPLES
    ///   wai pipeline validate scientific-research
    ///   wai pipeline validate
    Validate {
        /// Pipeline name (validates all if omitted)
        name: Option<String>,
    },

    /// Lock the current step's artifacts with SHA-256 hashes
    ///
    /// Computes SHA-256 hashes for all artifacts tagged with the current step,
    /// writes .lock sidecar files, and marks the step as locked in run state.
    /// Record a disclosed gate bypass in the active run's ledger
    ///
    /// Hooks cannot self-record a `--no-verify` bypass — the flag skips
    /// them — so the agent records it explicitly at bypass time. Appends
    /// a timestamped entry to the active run's state ledger (telemetry
    /// only, not enforcement). With no active run this is a silent no-op.
    ///
    /// EXAMPLES
    ///   wai pipeline bypass "skipped pre-push hook: flaky timing test"
    Bypass {
        /// Disclosed reason for the bypass (recorded verbatim in the ledger)
        reason: String,
    },

    ///
    /// EXAMPLES
    ///   wai pipeline lock
    Lock,

    /// Verify integrity of locked pipeline artifacts
    ///
    /// Recomputes SHA-256 hashes for all locked artifacts and compares
    /// against stored lock metadata. Exits non-zero on mismatch.
    ///
    /// EXAMPLES
    ///   wai pipeline verify
    Verify,
}

#[derive(Subcommand)]
pub enum AutonomyCommands {
    /// Lower a lane's autonomy level (the only human override; monotone)
    ///
    /// Records `override = {level, by, at}` in the lane's tracked state file
    /// at `.wai/autonomy/<repo>__<lane>.toml` and counts as a transition:
    /// promotion windows restart from it. Equal or higher targets (and the
    /// L0 floor without `--to`) are rejected with an error naming the
    /// current level — no verb raises a level; levels rise only through
    /// automatic promotion.
    ///
    /// EXAMPLES
    ///   wai autonomy lower wai design --to L0
    ///   wai autonomy lower wai afk
    Lower {
        /// Repo key of the lane (slug-matched against the state filename)
        repo: String,

        /// Lane key to lower (e.g. afk, design, hitl)
        lane: String,

        /// Target level (L0|L1|L2); without it, lowers one step (floor L0)
        #[arg(long, value_name = "LEVEL")]
        to: Option<String>,

        /// Override author (defaults to git config user.name)
        #[arg(long, value_name = "WHO")]
        by: Option<String>,
    },

    /// Show per-(repo × lane) autonomy levels, aggregates, and thresholds
    ///
    /// Read-only: reports each known lane's level (implicit L0 when no state
    /// file exists), the rolling and since-transition escape aggregates,
    /// next-threshold distance, the recorded override, and the main-health
    /// watcher summary (stale or absent observations warn and never trip a
    /// breaker). An invalid state file fails safe: the command errors naming
    /// the file.
    ///
    /// EXAMPLES
    ///   wai autonomy status
    ///   wai autonomy status --json
    Status {
        /// Output machine-readable JSON (stable contract shape)
        #[arg(long)]
        json: bool,
    },
}

/// Audit verdict verbs (wai-vqd8.20, EGRP Q7): the human's answer to a
/// ship-time audit sample.
#[derive(Subcommand)]
pub enum AuditCommands {
    /// Record the human verdict on a sampled ticket
    ///
    /// The verdict applies only to tickets the ship-time sampler drew — a
    /// sampled `audit_draw` event in the metrics store; anything else is
    /// rejected with no record. `good` closes the sample; `escaped` also
    /// files a bd bug (found_by: human, escaped_from: <ticket>)
    /// de-duplicated by fingerprint.
    ///
    /// EXAMPLES
    ///   wai audit verdict wai-vqd8.20 good
    ///   wai audit verdict wai-vqd8.20 escaped --note "gate missed the flake"
    Verdict {
        /// Ticket the sample was drawn over
        ticket: String,

        /// good | escaped
        verdict: String,

        /// Free-text observation recorded with the verdict
        #[arg(long, value_name = "TEXT")]
        note: Option<String>,
    },
}
