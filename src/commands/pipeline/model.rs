//! Pipeline definition model types: steps, gates, runs, locks.

use serde::Deserialize;

// ─── Data structures ─────────────────────────────────────────────────────────

// ── New TOML-based pipeline model ────────────────────────────────────────────

/// One step in a TOML pipeline definition.
///
/// Stored as `[[steps]]` entries in a `.wai/resources/pipelines/<name>.toml` file.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PipelineStep {
    pub id: String,
    pub prompt: String,
    /// Optional gate configuration for this step.
    #[serde(default)]
    pub gate: Option<StepGate>,
    /// When true, artifacts for this step are locked (SHA-256 hashed) on advancement.
    #[serde(default)]
    pub lock: bool,
}

/// Gate configuration for a pipeline step.
///
/// Gates are evaluated in order: structural → procedural → verify → coverage
/// → oracle → approval.
/// The first failing tier blocks advancement.
#[derive(Debug, Clone, serde::Deserialize, Default)]
pub struct StepGate {
    pub structural: Option<StructuralGate>,
    pub procedural: Option<ProceduralGate>,
    #[serde(default)]
    pub verify: Option<VerifyGate>,
    pub coverage: Option<CoverageGate>,
    #[serde(default)]
    pub oracles: Vec<OracleGate>,
    pub approval: Option<ApprovalGate>,
}

/// Structural gate: verify minimum artifact counts for this step.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct StructuralGate {
    /// Minimum number of artifacts required.
    pub min_artifacts: usize,
    /// Optional filter: only count artifacts of these types (research, plan, design, etc.).
    #[serde(default)]
    pub types: Vec<String>,
}

/// Procedural gate: verify review coverage for step artifacts.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ProceduralGate {
    /// Require a review artifact for each reviewable artifact.
    #[serde(default)]
    pub require_review: bool,
    /// Which artifact types require reviews. Defaults to all except "review".
    #[serde(default)]
    pub review_types: Vec<String>,
    /// Maximum allowed critical-severity findings (default: no limit).
    pub max_critical: Option<u32>,
    /// Maximum allowed high-severity findings (default: no limit).
    pub max_high: Option<u32>,
    /// Require the test pass to be a distinct spawned lane (editor≠tester,
    /// wai-2how): a run-tied spawn checkpoint stamped `--lane test` must
    /// exist for this step, its session must differ from every `--lane edit`
    /// session of the run, and its brief must not embed editor context.
    #[serde(default)]
    pub require_distinct_tester: Option<bool>,
    /// Require a review artifact tied to this run and this step, each
    /// declaring an explicit `severity:` frontmatter (wai-vqd8.26). Severity
    /// maxima, when set, are evaluated over the step's own review artifacts.
    #[serde(default)]
    pub require_step_review: bool,
    /// Require a resolved review of the run before advancing (wai-vqd8.26):
    /// a review tagged with this step (the fix-review step) if one exists,
    /// else the latest review of the run; `max_critical`/`max_high` apply to
    /// it. Missing review artifact for the run at this point is a failure.
    #[serde(default)]
    pub require_resolved_review: bool,
    /// Require the named lane to be spawned via a checkpoint tied to this
    /// run and step (wai-vqd8.13); every review artifact on the step must
    /// carry `produced_by:` equal to such a checkpoint's session. The value
    /// `"test"` is equivalent to `require_distinct_tester` (one shared code
    /// path); `"review"` is the ro5u-review spawn gate.
    #[serde(default)]
    pub require_spawned_lane: Option<String>,
    /// Require a passing batch issue-review before advancing (wai-vqd8.7,
    /// EGRP Q12): an artifact of this run must carry a `ticket:<id>` tag
    /// (the claim) and the latest `issue-review` batch artifact listing
    /// that id must have `verdict: pass`.
    #[serde(default)]
    pub require_batch_review: bool,
}

/// Verify gate: run-level verification checks evaluated as their own tier,
/// after procedural and before coverage (wai-vqd8.24/.5/.6, EGRP G2/G6/G8).
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct VerifyGate {
    /// Skip ledger (wai-vqd8.24, EGRP G2/FM-09): every skip-test marker
    /// added in the run's diff must carry
    /// `ticket:<existing-bd-id> until:<YYYY-MM-DD>`; missing annotation or
    /// expired date fails. Git being unavailable degrades the gate to a
    /// non-blocking note.
    #[serde(default)]
    pub skip_ledger: bool,
    /// Require TWO independent review spawns when the run's diff is
    /// high-risk (wai-vqd8.5, EGRP G6): risk triggers from path globs
    /// (`.wai/resources/high-risk.toml`) and artifact labels. The second
    /// reviewer's brief must not name the first review's artifact (blind);
    /// the finding-set overlap decides E3 vs INSUFFICIENT (wai-vqd8.14).
    /// Not high-risk, one reviewer suffices.
    #[serde(default)]
    pub require_second_reviewer: bool,
    /// Review canary check (wai-vqd8.6, EGRP G8): every canary record of
    /// this run must be found by this step's reviews — a missed seeded
    /// defect is a `META:` failure naming the reviewer model. No record =
    /// no injection happened = pass.
    #[serde(default)]
    pub canary_check: bool,
    /// E2 falsifier execution (wai-vqd8.4, EGRP G4/G2): wai itself runs
    /// each open E2 finding's falsifier (encoded in its `evidence` as
    /// `command=<shell cmd> expect_fail_for=<reason>`) against the run's
    /// latest review. A falsifier that fails at HEAD with the claimed
    /// reason confirms the finding as E2 and hash-locks its falsifier
    /// files (wai-vqd8.23); one that passes at HEAD rejects the finding as
    /// not-E2. Both outcomes are recorded by wai as notes — this check
    /// never blocks on its own.
    #[serde(default)]
    pub e2_falsifier: bool,
    /// Arbiter severity audit (wai-vqd8.22, EGRP G3/Q11 interim): at this
    /// step wai — not the reviewer — samples every HIGH+ finding plus a 20%
    /// draw of MEDIUM/LOW (ranked by a hash of finding id + run id,
    /// independent of review ordering) and asks the typed severity question.
    /// Unavailable TypeSafe degrades the run's audit ledger (EGRP G9);
    /// confirmed downgrades record META flags (wai-vqd8.17) while the
    /// original rating stays on the finding, pending re-rating.
    /// Observational: the ledger lives beside the run yml
    /// (`severity-audit/<run-id>.json`); the audit never blocks on its own.
    #[serde(default)]
    pub severity_audit: bool,
}

impl ProceduralGate {
    /// Whether this gate demands the distinct-tester lane proof (wai-2how).
    pub fn requires_distinct_tester(&self) -> bool {
        self.require_distinct_tester == Some(true)
    }
}

/// Coverage gate: require an input coverage manifest before advancing.
///
/// A coverage manifest is a wai artifact of type `review` tagged with
/// `coverage-manifest:<step-id>`, listing each input artifact with a disposition.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct CoverageGate {
    /// When true, require a coverage manifest artifact before advancing.
    #[serde(default)]
    pub require_input_manifest: bool,
}

/// Oracle gate: run a user-defined script to validate artifacts.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct OracleGate {
    pub name: String,
    /// Explicit command override (bypasses name resolution).
    pub command: Option<String>,
    /// Description shown in gate status output.
    #[allow(dead_code)] // Used by `wai pipeline show` (wai-zjt6)
    pub description: Option<String>,
    /// Timeout in seconds (default: 30).
    pub timeout: Option<u64>,
    /// Scope: "artifact" (default, one invocation per artifact) or "all" (one invocation with all paths).
    pub scope: Option<String>,
}

/// Approval gate: require explicit human approval before advancing.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ApprovalGate {
    pub required: bool,
    /// Message shown when approval is needed.
    pub message: Option<String>,
}

/// A pipeline definition deserialized from a TOML file.
///
/// The TOML format uses a `[pipeline]` table and `[[steps]]` arrays:
/// ```toml
/// [pipeline]
/// name = "feature"
/// description = "Full feature workflow"
///
/// [[steps]]
/// id = "research"
/// prompt = "Research {topic}: gather background, constraints, prior art."
/// ```
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PipelineDefinition {
    pub name: String,
    pub description: Option<String>,
    pub steps: Vec<PipelineStep>,
    /// Optional metadata for discoverability (managed block, suggest).
    #[serde(default)]
    #[allow(dead_code)] // Read via lib workspace.rs for managed block generation
    pub metadata: Option<PipelineMetadataSection>,
}

/// Optional `[pipeline.metadata]` section for discoverability.
#[derive(Debug, Clone, serde::Deserialize, Default)]
#[allow(dead_code)] // Fields read via lib workspace.rs for managed block generation
pub struct PipelineMetadataSection {
    /// When to suggest this pipeline (human-readable description).
    pub when: Option<String>,
    /// Skill names this pipeline depends on.
    #[serde(default)]
    pub skills: Vec<String>,
}

/// Lock metadata written to a `.lock` sidecar TOML file.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[allow(dead_code)] // Used by pipeline lock commands (wai-yh5v, wai-bzrp)
pub struct ArtifactLock {
    pub artifact: String,
    pub locked_at: String,
    pub lock_hash: String,
    pub pipeline_run: String,
    pub pipeline_step: String,
}

/// One disclosed gate bypass recorded in a run's ledger (wai-giqg, R2 of
/// harden-orchestration-gates). Hooks cannot self-record a `--no-verify`
/// bypass — the flag skips them — so the agent records it explicitly via
/// `wai pipeline bypass <reason>`. Ledger-only: telemetry, not enforcement.
#[derive(Debug, serde::Serialize, Deserialize)]
pub struct BypassEntry {
    pub timestamp: String,
    pub reason: String,
}

/// TypeSafe unavailability recorded on a run (EGRP G9, wai-vqd8.30): the
/// severity-audit client could not run (key absent, request error, non-2xx,
/// unusable response). A degraded run counts as unverified — gates must not
/// pass it on self-reported validation alone.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DegradedFlag {
    /// Why the run degraded; suitable for a `DEGRADED: <reason>` line.
    pub reason: String,
    /// ISO 8601 timestamp of the degradation.
    pub at: String,
}

/// Run state stored at `.wai/pipeline-runs/<run-id>.yml`.
#[derive(Debug, serde::Serialize, Deserialize)]
pub struct PipelineRun {
    pub run_id: String,
    pub pipeline: String,
    pub topic: String,
    pub created_at: String,
    /// Index of the current (not-yet-completed) step; equals total step count when done.
    pub current_step: usize,
    /// Per-step approval timestamps (step_id → ISO 8601 timestamp).
    #[serde(default)]
    pub approvals: std::collections::HashMap<String, String>,
    /// Epic coordination (wai-vx02.3): set on parent runs coordinating the
    /// child runs of a beads epic.
    #[serde(default)]
    pub epic: Option<String>,
    /// Ready child issue ids discovered at epic start (parent runs).
    #[serde(default)]
    pub child_issues: Vec<String>,
    /// Run ids of child runs spawned under this epic (parent runs).
    #[serde(default)]
    pub child_runs: Vec<String>,
    /// Path (project-root-relative) of the handoff artifact recorded for this
    /// run's topic via `wai handoff create` (wai-vx02.5).
    #[serde(default)]
    pub handoff_artifact: Option<String>,
    /// Disclosed gate bypasses recorded during this run (wai-giqg). Older run
    /// state files predate the ledger — absent means empty, not error.
    #[serde(default)]
    pub bypasses: Vec<BypassEntry>,
    /// DEGRADED marker (EGRP G9, wai-vqd8.30): TypeSafe verification was
    /// unavailable during this run; never silently skipped. Older run state
    /// files predate the flag — absent means None, not error.
    #[serde(default)]
    pub degraded: Option<DegradedFlag>,
}

/// Validation issue found during pipeline definition checking.
#[derive(Debug)]
pub struct ValidationIssue {
    pub level: ValidationLevel,
    pub message: String,
}

#[derive(Debug, PartialEq)]
pub enum ValidationLevel {
    Error,
    Warn,
}

// ─── Entry point ─────────────────────────────────────────────────────────────
