use crate::config::BUILTIN_PIPELINE_TEMPLATES_HELP;

#[derive(Clone, Copy)]
pub struct HelpContent {
    pub about: &'static str,
    pub examples: &'static [(&'static str, &'static str)],
    pub options: &'static [&'static str],
    pub advanced_options: &'static [&'static str],
    pub env_vars: &'static [(&'static str, &'static str)],
    pub internals: &'static [&'static str],
}

static HELP_ENTRIES: &[(&str, HelpContent)] = &[
    (
        "status",
        HelpContent {
            about: "Check project status and suggest next steps",
            examples: &[
                ("wai status", "Quick project overview"),
                ("wai status -v", "Detailed status with section breakdowns"),
                ("wai status --json", "Machine-readable status output"),
            ],
            options: &[],
            advanced_options: &["--json    Output machine-readable JSON for scripting"],
            env_vars: &[
                ("NO_COLOR", "Disable colored output"),
                ("WAI_LOG", "Set log level (trace, debug, info, warn, error)"),
                (
                    "WAI_PROJECT",
                    "Session-scoped project binding (overrides auto-detect)",
                ),
            ],
            internals: &[
                "Reads .wai/projects/*/.state for phase info",
                "Runs on_status plugin hooks for enrichment",
                "Scans openspec/changes/ for task progress",
            ],
        },
    ),
    (
        "init",
        HelpContent {
            about: "Initialize wai in the current directory",
            examples: &[
                ("wai init", "Initialize with directory name as project"),
                ("wai init --name my-project", "Initialize with custom name"),
            ],
            options: &[],
            advanced_options: &["--name <NAME>    Project name (defaults to directory name)"],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Creates .wai/ PARA directory structure",
                "Generates config.toml with project metadata",
                "Sets up agent-config with .projections.yml",
            ],
        },
    ),
    (
        "new",
        HelpContent {
            about: "Create a new project, area, or resource",
            examples: &[
                ("wai new project my-app", "Create a new project"),
                ("wai new area dev-standards", "Create a new area"),
                ("wai new resource cheatsheets", "Create a new resource"),
            ],
            options: &[],
            advanced_options: &["-t, --template <TPL>    Use a project template"],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Creates subdirectories under .wai/projects|areas|resources",
                "Initializes .state file with research phase for projects",
            ],
        },
    ),
    (
        "add",
        HelpContent {
            about: "Add artifacts (research, plans, designs, reviews) to a project",
            examples: &[
                (
                    "wai add research \"API design notes\"",
                    "Add research notes inline",
                ),
                (
                    "wai add research --file notes.md",
                    "Import research from file",
                ),
                ("wai add plan \"v2 migration plan\"", "Add a plan document"),
                (
                    "wai add design \"auth system design\"",
                    "Add a design document",
                ),
                (
                    "wai add review --reviews findings.md --verdict pass",
                    "Add a review artifact for an existing artifact",
                ),
            ],
            options: &[],
            advanced_options: &[
                "-f, --file <PATH>       Import content from a file",
                "-p, --project <NAME>    Associate with a specific project",
                "-t, --tags <TAGS>       Comma-separated tags (merged with pipeline-run tag)",
                "--reviews <FILENAME>    Target artifact this review covers (required for review)",
                "--verdict <VERDICT>     Review verdict: pass, fail, or needs-work",
                "--severity <COUNTS>     Severity counts (e.g. critical:0,high:1,medium:3,low:2)",
                "--skill <NAME>          Skill that produced this review",
                "--bead <ID>             Link artifact to a beads issue ID",
                "--corrects <PATH>       Path to the artifact this review or evidence corrects",
            ],
            env_vars: &[
                ("NO_COLOR", "Disable colored output"),
                (
                    "WAI_PROJECT",
                    "Fallback project when --project not specified",
                ),
                (
                    "WAI_PIPELINE_RUN",
                    "Auto-tag artifact with pipeline-run:<id> when set",
                ),
            ],
            internals: &[
                "Stores artifacts as timestamped files under project directories",
                "Tags are stored in YAML frontmatter",
                "WAI_PIPELINE_RUN tag is merged with any --tags value",
            ],
        },
    ),
    (
        "add skill",
        HelpContent {
            about: "Add a new agent skill to the repository",
            examples: &[
                ("wai add skill my-skill", "Create a blank skill"),
                (
                    "wai add skill issue/gather --template gather",
                    "Create from built-in gather template",
                ),
                (
                    "wai add skill ubiquitous-language --template ubiquitous-language",
                    "Scaffold ubiquitous-language skill",
                ),
            ],
            options: &[],
            advanced_options: &[
                "--template <TPL>    Built-in templates: gather, create, tdd, rule-of-5, ubiquitous-language",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Skill stored in .wai/resources/agent-config/skills/<name>/SKILL.md",
                "Hierarchical skill names use one '/' separator (e.g. issue/gather)",
                "'wai resource add skill' is deprecated — prefer 'wai add skill'",
            ],
        },
    ),
    (
        "phase",
        HelpContent {
            about: "Show or change the current project phase",
            examples: &[
                ("wai phase show", "Display current phase"),
                ("wai phase next", "Advance to next phase"),
                ("wai phase back", "Return to previous phase"),
                ("wai phase set implement", "Jump to a specific phase"),
            ],
            options: &[],
            advanced_options: &[],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Phases: research → design → plan → implement → review → archive",
                "State persisted in .wai/projects/<name>/.state",
            ],
        },
    ),
    (
        "sync",
        HelpContent {
            about: "Sync agent configs to tool-specific locations",
            examples: &[
                ("wai sync", "Sync all agent configs"),
                (
                    "wai sync --status",
                    "Check sync status without modifying files",
                ),
            ],
            options: &[],
            advanced_options: &[
                "--status          Only show sync status without modifying files",
                "--from-main       Sync from the main branch of the source repo",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Reads .projections.yml for tool-specific mappings",
                "Copies/symlinks config files to target locations",
            ],
        },
    ),
    (
        "search",
        HelpContent {
            about: "Search across all artifacts",
            examples: &[
                ("wai search \"authentication\"", "Search all artifacts"),
                (
                    "wai search \"auth\" --type research",
                    "Search only research artifacts",
                ),
                ("wai search \"TODO\" --in my-app", "Search within a project"),
                (
                    "wai search \"api.*v2\" --regex",
                    "Search with regex pattern",
                ),
            ],
            options: &["-n, --limit <N>  Show up to N results (default: 20)"],
            advanced_options: &[
                "--type <TYPE>    Filter by artifact type (research, plan, design, handoff)",
                "--in <PROJECT>   Search within a specific project",
                "--regex          Treat query as regular expression",
                "--tag <TAG>      Filter by frontmatter tag (repeatable)",
                "--latest         Return only the most recently dated match",
                "-C <N>           Show N lines of context around each match",
                "--include-memories  Include beads memories in search results",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Walks .wai/ directory tree recursively",
                "Uses regex crate for pattern matching",
            ],
        },
    ),
    (
        "show",
        HelpContent {
            about: "Show information about items",
            examples: &[
                ("wai show", "Show overview of all items"),
                ("wai show my-app", "Show details for a specific item"),
            ],
            options: &[],
            advanced_options: &[],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &["Aggregates data from projects, areas, and resources"],
        },
    ),
    (
        "doctor",
        HelpContent {
            about: "Diagnose workspace health",
            examples: &[
                ("wai doctor", "Run all health checks"),
                ("wai doctor --fix", "Automatically fix issues"),
                ("wai doctor --json", "Machine-readable diagnostics"),
            ],
            options: &[],
            advanced_options: &[
                "--fix     Automatically fix issues where possible",
                "--json    Output results as JSON",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Checks PARA directory structure integrity",
                "Validates config.toml syntax",
                "Verifies plugin tool availability in PATH",
                "Validates project .state files",
            ],
        },
    ),
    (
        "feedback",
        HelpContent {
            about: "File an issue against wai's upstream repository",
            examples: &[
                ("wai feedback bug", "File a bug report"),
                (
                    "wai feedback --from-last-error",
                    "Build report from the last error",
                ),
                ("wai feedback --dry-run", "Preview the issue without filing"),
                (
                    "wai feedback friction --title \"slow startup\"",
                    "File a friction report with a custom title",
                ),
            ],
            options: &[],
            advanced_options: &[
                "-t, --title <TITLE>       Issue title (required unless --from-last-error)",
                "--body <BODY>             Issue body (defaults to error with --from-last-error)",
                "--from-last-error         Build report from the most recent error-scratch",
                "--dry-run                 Print the issue and gh line without filing",
                "--web                     Open a prefilled browser URL",
                "--no-context              Omit environment context from the body",
                "--json                    Emit a JSON envelope",
            ],
            env_vars: &[],
            internals: &[
                "Gathers environment context, redacts secrets, files via gh",
                "Fallback: --web then manual copy-paste if gh is unavailable",
                "Kinds: bug, friction, docs-gap, aix-gap, idea",
            ],
        },
    ),
    (
        "handoff",
        HelpContent {
            about: "Generate handoff documents",
            examples: &[(
                "wai handoff create my-app",
                "Generate handoff for a project",
            )],
            options: &[],
            advanced_options: &[],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Aggregates research, plans, and designs into a single document",
                "Includes phase history and timeline",
            ],
        },
    ),
    (
        "plugin",
        HelpContent {
            about: "Manage plugins",
            examples: &[
                ("wai plugin list", "List all available plugins"),
                ("wai plugin enable openspec", "Enable a plugin"),
                ("wai plugin disable beads", "Disable a plugin"),
            ],
            options: &[],
            advanced_options: &[],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Plugins are defined in .wai/plugins/",
                "Plugin detection based on marker files",
            ],
        },
    ),
    (
        "config",
        HelpContent {
            about: "Manage agent configuration files",
            examples: &[
                ("wai config list", "List all config files"),
                ("wai config add skill my-skill.md", "Add a skill config"),
                ("wai config edit skills/my-skill.md", "Edit a config file"),
            ],
            options: &[],
            advanced_options: &[],
            env_vars: &[("EDITOR", "Editor to use for wai config edit")],
            internals: &[
                "Configs stored in .wai/resources/agent-config/",
                "Types: skills, rules, context",
            ],
        },
    ),
    (
        "timeline",
        HelpContent {
            about: "View chronological timeline of artifacts",
            examples: &[
                ("wai timeline my-app", "View full project timeline"),
                (
                    "wai timeline my-app --from 2026-01-01",
                    "Timeline from a date",
                ),
                ("wai timeline my-app --reverse", "Oldest entries first"),
            ],
            options: &[],
            advanced_options: &[
                "--from <DATE>    Show entries from this date (YYYY-MM-DD)",
                "--to <DATE>      Show entries up to this date (YYYY-MM-DD)",
                "--reverse        Show oldest entries first",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Reads artifact timestamps from filenames",
                "Sorts by date, newest first by default",
            ],
        },
    ),
    (
        "move",
        HelpContent {
            about: "Move items between PARA categories",
            examples: &[
                (
                    "wai move old-project archives",
                    "Archive a completed project",
                ),
                ("wai move my-area projects", "Promote an area to a project"),
            ],
            options: &[],
            advanced_options: &[],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &["Moves directory between .wai/projects|areas|resources|archives"],
        },
    ),
    (
        "import",
        HelpContent {
            about: "Import existing tool configurations",
            examples: &[
                ("wai import .claude/", "Import Claude config files"),
                ("wai import .cursorrules", "Import Cursor rules"),
            ],
            options: &[],
            advanced_options: &[],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Copies files into .wai/resources/agent-config/",
                "Detects config type from file structure",
            ],
        },
    ),
    (
        "pipeline",
        HelpContent {
            about: "Manage pipelines (ordered multi-step workflows)",
            examples: &[
                (
                    "wai pipeline init my-workflow",
                    "Scaffold a generic pipeline",
                ),
                (
                    "wai pipeline init tdd-ro5",
                    "Scaffold from a built-in template",
                ),
                (
                    "wai pipeline init epic-orchestrator",
                    "Scaffold the orchestrator + subagents loop",
                ),
                (
                    "wai pipeline start my-workflow --topic=auth-refactor",
                    "Start a pipeline run",
                ),
                ("wai pipeline next", "Advance to the next step"),
                (
                    "wai pipeline check",
                    "Evaluate all gates for the current step",
                ),
                (
                    "wai pipeline approve",
                    "Record human approval for the current step",
                ),
                (
                    "wai pipeline suggest \"auth login\"",
                    "Discover matching pipelines",
                ),
                ("wai pipeline list", "List all pipelines"),
            ],
            options: &[],
            advanced_options: &[
                "init <NAME>                 Scaffold a pipeline TOML definition",
                BUILTIN_PIPELINE_TEMPLATES_HELP,
                "start <NAME> --topic <SLUG> Start a run with {topic} substitution",
                "status <NAME> --run <ID>    Filter status to a single run",
                "gates [NAME] --step <ID>    Inspect configured gates",
                "check [--oracle <NAME>]     Evaluate current-step gates without advancing",
                "approve                     Record human approval for the current step",
            ],
            env_vars: &[
                ("NO_COLOR", "Disable colored output"),
                (
                    "WAI_PIPELINE_RUN",
                    "Optional override for the active run; `wai add` auto-tags artifacts",
                ),
            ],
            internals: &[
                "Pipeline definitions stored in .wai/resources/pipelines/<name>.toml",
                "Run state stored in .wai/resources/pipelines/<name>/runs/<id>.yml",
                "Artifact lookup uses pipeline-run:<id> and pipeline-step:<id> tags",
            ],
        },
    ),
    (
        "pipeline start",
        HelpContent {
            about: "Start a new TOML pipeline run",
            examples: &[
                (
                    "wai pipeline start feature --topic=auth-refactor",
                    "Start a run with {topic} substitution",
                ),
                (
                    "wai pipeline start review --topic=\"my feature\"",
                    "Topic strings are slugified into the run ID",
                ),
                (
                    "wai pipeline start epic --epic=WAI-123",
                    "Coordinate a beads epic's ready children",
                ),
            ],
            options: &[],
            advanced_options: &[
                "--topic <SLUG>   Topic for {topic} substitution in step prompts",
                "--epic <EPIC_ID> Discover ready children via `bd ready --json` (parent filter)",
            ],
            env_vars: &[(
                "WAI_PIPELINE_RUN",
                "Printed export line sets the active run",
            )],
            internals: &[
                "Loads and validates .wai/resources/pipelines/<name>.toml",
                "Writes run state to .wai/pipeline-runs/<run-id>.yml and .last-run",
                "Steps declaring an approval gate print a human checkpoint hint",
            ],
        },
    ),
    (
        "pipeline approve",
        HelpContent {
            about: "Record human approval for the current pipeline step",
            examples: &[(
                "wai pipeline approve",
                "Approve the current step of the active run",
            )],
            options: &[],
            advanced_options: &[],
            env_vars: &[(
                "WAI_PIPELINE_RUN",
                "Optional override for the active run; `wai add` auto-tags artifacts",
            )],
            internals: &[
                "Sets an approval timestamp in the run state",
                "Required by steps that declare an approval gate",
                "Approval is invalidated if new artifacts are created after it",
            ],
        },
    ),
    (
        "pipeline gates",
        HelpContent {
            about: "Show gate requirements and live status for a pipeline step",
            examples: &[
                ("wai pipeline gates", "Live status for the current step"),
                (
                    "wai pipeline gates scientific-research --step=generate",
                    "Inspect a specific pipeline's step",
                ),
            ],
            options: &[],
            advanced_options: &[
                "[NAME]             Pipeline name (required if no active run)",
                "--step <ID>        Step ID to display gates for",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Gates evaluate in order: structural → procedural → coverage → oracle → approval",
            ],
        },
    ),
    (
        "pipeline check",
        HelpContent {
            about: "Evaluate all gates for the current step without advancing",
            examples: &[
                (
                    "wai pipeline check",
                    "Run every gate check for the current step",
                ),
                (
                    "wai pipeline check --oracle=dimensional-analysis",
                    "Run a single oracle against all applicable artifacts",
                ),
            ],
            options: &[],
            advanced_options: &[
                "--oracle <NAME>    Run only this oracle against all applicable artifacts",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &["Does NOT advance the step — use `wai pipeline next` for that"],
        },
    ),
    (
        "close",
        HelpContent {
            about: "Wrap up a session: create a handoff and show next steps",
            examples: &[
                ("wai close", "Close current session (auto-detects project)"),
                (
                    "wai close --project my-app",
                    "Close a specific project's session",
                ),
            ],
            options: &[],
            advanced_options: &[
                "-p, --project <NAME>    Project name (auto-detected when only one exists)",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Creates a handoff artifact under .wai/projects/<name>/",
                "Writes .wai/.pending-resume signal for wai prime to detect",
            ],
        },
    ),
    (
        "prime",
        HelpContent {
            about: "Orient yourself at session start: project, phase, last handoff, and suggested next step",
            examples: &[
                (
                    "wai prime",
                    "Orient for current session (auto-detects project)",
                ),
                (
                    "wai prime --project my-app",
                    "Orient for a specific project",
                ),
            ],
            options: &[],
            advanced_options: &[
                "-p, --project <NAME>    Project name (auto-detected when only one exists)",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Detects .wai/.pending-resume and shows RESUMING banner when present",
                "Reads the most recent handoff artifact for next-step suggestions",
            ],
        },
    ),
    (
        "why",
        HelpContent {
            about: "Ask why a decision was made (LLM-powered reasoning oracle)",
            examples: &[
                (
                    "wai why \"why use TOML for config?\"",
                    "Ask a natural language question",
                ),
                ("wai why src/config.rs", "Explain a specific file's history"),
                (
                    "wai why --no-llm \"auth design\"",
                    "Force fallback to wai search",
                ),
            ],
            options: &[],
            advanced_options: &[
                "--no-llm    Skip LLM and fall back to wai search",
                "--json      Output machine-readable JSON",
            ],
            env_vars: &[
                ("NO_COLOR", "Disable colored output"),
                ("ANTHROPIC_API_KEY", "API key for Claude LLM backend"),
            ],
            internals: &[
                "LLM backend configured via [llm] section in .wai/config.toml",
                "Backends: claude, claude-cli, agent (auto-detect), ollama",
                "Falls back to wai search when no LLM is available",
            ],
        },
    ),
    (
        "reflect",
        HelpContent {
            about: "Synthesize session context into project-specific AI guidance",
            examples: &[
                (
                    "wai reflect",
                    "Synthesize and inject into CLAUDE.md/AGENTS.md",
                ),
                ("wai reflect --dry-run", "Preview changes without writing"),
                (
                    "wai reflect --conversation chat.md",
                    "Include conversation transcript",
                ),
                ("wai reflect --output agents.md", "Write only to AGENTS.md"),
            ],
            options: &[],
            advanced_options: &[
                "-p, --project <NAME>         Project name (auto-detected when only one exists)",
                "-c, --conversation <FILE>    Path to conversation transcript (richest context)",
                "-o, --output <TARGET>        Output target: claude.md, agents.md, or both",
                "    --dry-run                Show what would change without writing",
                "-y, --yes                    Skip confirmation prompt",
                "    --save-memories          Save insights as beads memories",
            ],
            env_vars: &[
                ("NO_COLOR", "Disable colored output"),
                ("ANTHROPIC_API_KEY", "API key for Claude LLM backend"),
            ],
            internals: &[
                "Injects result into CLAUDE.md/AGENTS.md as a WAI:REFLECT block",
                "Context sources (ranked): conversation > handoffs > research/design/plan",
                "Reuses [llm] config from .wai/config.toml",
            ],
        },
    ),
    (
        "ls",
        HelpContent {
            about: "List all wai projects across workspaces (default root: $HOME)",
            examples: &[
                ("wai ls", "Scan $HOME for wai workspaces (default depth 3)"),
                ("wai ls --root ~/dev", "Scan a custom root directory"),
                ("wai ls --depth 2", "Limit scan to 2 levels deep"),
                ("wai ls --timeout 5", "Stop scanning after 5 seconds"),
            ],
            options: &[],
            advanced_options: &[
                "-r, --root <PATH>    Root directory to scan (default: $HOME)",
                "-d, --depth <N>      Maximum scan depth (default: 3)",
                "-t, --timeout <S>    Stop scanning after this many seconds (default: 10)",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Walks the filesystem looking for .wai/ directories",
                "Reads phase and beads issue counts from each workspace",
            ],
        },
    ),
    (
        "tutorial",
        HelpContent {
            about: "Run the interactive quickstart tutorial",
            examples: &[("wai tutorial", "Start the interactive quickstart tutorial")],
            options: &[],
            advanced_options: &[],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &["Guides through init, new project, add artifact, and phase commands"],
        },
    ),
    (
        "resource",
        HelpContent {
            about: "Manage resources (skills, rules, context)",
            examples: &[
                ("wai resource add skill my-skill", "Add a new skill"),
                (
                    "wai resource add skill issue/gather --template gather",
                    "Add skill from template",
                ),
                ("wai resource list skills", "List all skills"),
                (
                    "wai resource install issue/gather --global",
                    "Install skill globally",
                ),
                (
                    "wai resource export issue/gather --output skills.tar.gz",
                    "Export skills to archive",
                ),
                (
                    "wai resource import skills --from ./other",
                    "Import skills from directory",
                ),
                (
                    "wai resource import archive skills.tar.gz",
                    "Import skills from archive",
                ),
            ],
            options: &[],
            advanced_options: &[
                "add skill --template <TPL>       Built-in templates: gather, create, tdd, rule-of-5, ubiquitous-language",
                "install   --global               Install to ~/.wai/resources/skills/",
                "install   --from-repo <PATH>     Copy skill from another repository",
                "export    --output <FILE>        Output tar.gz archive path",
                "import archive --yes             Overwrite existing skills without prompting",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Skills stored in .wai/resources/agent-config/skills/<name>/SKILL.md",
                "Hierarchical skill names use one '/' separator (e.g. issue/gather)",
                "Global skills stored in ~/.wai/resources/skills/",
            ],
        },
    ),
    (
        "way",
        HelpContent {
            about: "Show repo hygiene and agent workflow conventions — skills, rules, best practices",
            examples: &[
                ("wai way", "Show hygiene status for the current repo"),
                (
                    "wai way --fix skills",
                    "Scaffold missing recommended agent skills",
                ),
                (
                    "wai way --json",
                    "Machine-readable output for CI integration",
                ),
            ],
            options: &[],
            advanced_options: &[
                "--fix <CHECK>    Scaffold missing items for a check (e.g. skills)",
                "--json           Output machine-readable JSON",
            ],
            env_vars: &[("NO_COLOR", "Disable colored output")],
            internals: &[
                "Covers 11 areas: task runners, git hooks, editor config, docs, AI instructions,",
                "  LLM context, agent skills, CI/CD, dev containers, and release pipelines",
                "Works in any directory — a wai workspace is not required",
                "Always exits successfully; shows recommendations without enforcing them",
            ],
        },
    ),
];

pub fn command_help(name: &str) -> Option<HelpContent> {
    HELP_ENTRIES
        .iter()
        .find(|(entry_name, _)| *entry_name == name)
        .map(|(_, content)| *content)
}

const MAIN_HELP_QUICKSTART: &str = "QUICK START:\n\
  wai init                    Initialize in current directory\n\
  wai new project my-app      Create a new project\n\
  wai status                  Check project status\n\
  wai add research \"notes\"     Add research artifacts\n\
  wai phase next              Advance project phase\n\n";

const MAIN_HELP_COMMANDS: &str = "COMMANDS:\n\
  add       Add artifacts (research, plans, designs, reviews) to a project\n\
  agents-doc Print the version-matched agent guide for ddl agents sync\n\
  close     Wrap up a session and save handoff\n\
  config    Manage agent configuration files\n\
  doctor    Diagnose workspace health\n\
  feedback  File an issue against wai's upstream repository\n\
  handoff   Generate handoff documents\n\
  import    Import existing tool configurations\n\
  init      Initialize wai in the current directory\n\
  ls        List all wai projects across workspaces (default root: $HOME)\n\
  move      Move items between PARA categories\n\
  new       Create a new project, area, or resource\n\
  phase     Show or change the current project phase\n\
  pipeline  Manage pipelines (ordered multi-skill workflows)\n\
  plugin    Manage plugins\n\
  prime     Orient yourself at session start\n\
  reflect   Synthesize session context into AI guidance\n\
  resource  Manage resources (skills, rules, context)\n\
  search    Search across all artifacts\n\
  show      Show information about items\n\
  status    Check project status and suggest next steps\n\
  sync      Sync agent configs to tool-specific locations\n\
  timeline  View chronological timeline of artifacts\n\
  tutorial  Run the interactive quickstart tutorial\n\
  way       Check repository best practices\n\
  why       Ask why a decision was made (LLM-powered)\n\n";

const MAIN_HELP_OPTIONS: &str = "OPTIONS:\n\
  -v, --verbose...  Increase output verbosity (-v, -vv, -vvv)\n\
  -q, --quiet       Suppress non-error output\n\
  -h, --help        Print help\n\
  -V, --version     Print version\n";

pub fn render_main_help(verbose: u8) -> String {
    let mut out = String::new();

    out.push_str("wai /waɪ/ — know why it was built that way\n\n");
    out.push_str(MAIN_HELP_QUICKSTART);
    out.push_str(MAIN_HELP_COMMANDS);
    out.push_str(MAIN_HELP_OPTIONS);
    append_verbose_sections(&mut out, verbose);
    out.push_str("Run 'wai <command> --help' for more information on a command.\n");

    out
}

fn append_verbose_sections(out: &mut String, verbose: u8) {
    if verbose >= 1 {
        out.push_str("\nADVANCED OPTIONS:\n");
        out.push_str("      --json        Output machine-readable JSON\n");
        out.push_str("      --no-input    Disable interactive prompts\n");
        out.push_str("      --yes         Auto-confirm actions with defaults\n");
        out.push_str("      --safe        Run in read-only safe mode\n");
    }

    if verbose >= 2 {
        out.push_str("\nENVIRONMENT:\n");
        out.push_str("  NO_COLOR          Disable colored output\n");
        out.push_str("  WAI_LOG           Set log level (trace, debug, info, warn, error)\n");
        out.push_str(
            "  WAI_PROJECT       Session-scoped project binding (overrides auto-detect)\n",
        );
        out.push_str("  EDITOR            Editor for interactive editing commands\n");
        out.push_str("  WAI_PIPELINE_RUN  Auto-tag `wai add` artifacts with pipeline-run:<id>\n");
    }

    if verbose >= 3 {
        out.push_str("\nINTERNALS:\n");
        out.push_str("  Project data stored in .wai/ using PARA method\n");
        out.push_str("  Config: .wai/config.toml\n");
        out.push_str("  State: .wai/projects/<name>/.state (YAML)\n");
        out.push_str("  Plugins: .wai/plugins/ with marker-file detection\n");
        out.push_str("  Agent configs: .wai/resources/agent-config/\n");
    }

    if verbose == 0 {
        out.push_str(
            "\nUse -v for advanced options, -vv for environment variables, -vvv for internals.\n",
        );
    }
}

pub fn render_command_help(name: &str, verbose: u8) -> Option<String> {
    let help = command_help(name)?;

    let mut out = String::new();

    out.push_str(&format!("{}\n\n", help.about));

    if !help.examples.is_empty() {
        out.push_str("EXAMPLES:\n");
        for (cmd, desc) in help.examples {
            out.push_str(&format!("  {}{}# {}\n", cmd, padding(cmd, 38), desc));
        }
        out.push('\n');
    }

    if !help.options.is_empty() {
        out.push_str("OPTIONS:\n");
        for opt in help.options {
            out.push_str(&format!("  {}\n", opt));
        }
        out.push('\n');
    }

    if verbose >= 1 && !help.advanced_options.is_empty() {
        out.push_str("ADVANCED OPTIONS:\n");
        for opt in help.advanced_options {
            out.push_str(&format!("  {}\n", opt));
        }
        out.push('\n');
    }

    if verbose >= 2 && !help.env_vars.is_empty() {
        out.push_str("ENVIRONMENT:\n");
        for (var, desc) in help.env_vars {
            out.push_str(&format!("  {}{}  {}\n", var, padding(var, 14), desc));
        }
        out.push('\n');
    }

    if verbose >= 3 && !help.internals.is_empty() {
        out.push_str("INTERNALS:\n");
        for detail in help.internals {
            out.push_str(&format!("  {}\n", detail));
        }
        out.push('\n');
    }

    if verbose == 0 {
        out.push_str("Use -v for all options, -vv for env vars, -vvv for internals.\n");
    }

    Some(out)
}

fn padding(s: &str, target: usize) -> String {
    let len = s.len();
    if len >= target {
        "  ".to_string()
    } else {
        " ".repeat(target - len)
    }
}

pub fn try_render_help(args: &[String]) -> Option<String> {
    let has_help = args.iter().any(|a| a == "--help" || a == "-h");
    if !has_help {
        return None;
    }

    let mut verbose: u8 = 0;
    for arg in args.iter().skip(1) {
        if arg == "--verbose" {
            verbose = verbose.saturating_add(1);
        } else if arg.starts_with('-') && !arg.starts_with("--") {
            verbose = verbose.saturating_add(arg.chars().filter(|c| *c == 'v').count() as u8);
        }
    }

    // Collect up to two positional (non-flag) tokens so we can try compound
    // keys like "add skill" before falling back to the single-token key.
    let mut positional = args
        .iter()
        .skip(1)
        .filter(|a| !a.starts_with('-') && *a != "help");
    let first = positional.next();
    let second = positional.next();

    match (first, second) {
        (Some(verb), Some(noun)) => {
            let compound = format!("{verb} {noun}");
            render_command_help(&compound, verbose)
                .or_else(|| render_command_help(verb.as_str(), verbose))
        }
        (Some(cmd), None) => render_command_help(cmd.as_str(), verbose),
        _ => Some(render_main_help(verbose)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_help_flag_returns_none() {
        assert!(try_render_help(&args(&["wai", "add", "skill"])).is_none());
    }

    #[test]
    fn main_help_when_no_subcommand() {
        let out = try_render_help(&args(&["wai", "--help"])).unwrap();
        assert!(out.contains("wai"), "main help should mention wai");
    }

    #[test]
    fn single_subcommand_routes_correctly() {
        let out = try_render_help(&args(&["wai", "status", "--help"])).unwrap();
        assert!(out.contains("project status"), "status help about line");
    }

    #[test]
    fn compound_add_skill_routes_to_skill_help() {
        let out = try_render_help(&args(&["wai", "add", "skill", "--help", "-v"])).unwrap();
        assert!(
            out.contains("ubiquitous-language"),
            "add skill -v help should list ubiquitous-language template"
        );
    }

    #[test]
    fn compound_unknown_noun_falls_back_to_verb_help() {
        // "add unknown-noun" has no compound key, should fall back to "add" help
        let out = try_render_help(&args(&["wai", "add", "unknown-noun", "--help"])).unwrap();
        assert!(
            out.contains("Add artifacts"),
            "should fall back to 'add' help"
        );
    }

    #[test]
    fn resource_subcommand_routes_to_resource_help() {
        let out = try_render_help(&args(&["wai", "resource", "--help"])).unwrap();
        assert!(out.contains("Manage resources"));
    }

    #[test]
    fn compound_with_no_entry_for_either_returns_none() {
        // "totally unknown-verb" has no entry at all
        assert!(try_render_help(&args(&["wai", "totally", "unknown-verb", "--help"])).is_none());
    }

    #[test]
    fn pipeline_compound_keys_route_to_subcommand_help() {
        let cases = [
            ("start", "Start a new TOML pipeline run"),
            (
                "approve",
                "Record human approval for the current pipeline step",
            ),
            ("gates", "Show gate requirements and live status"),
            ("check", "Evaluate all gates for the current step"),
        ];
        for (noun, about) in cases {
            let out = try_render_help(&args(&["wai", "pipeline", noun, "--help"])).unwrap();
            assert!(
                out.contains(about),
                "pipeline {noun} --help should render its own usage"
            );
        }
    }
}
