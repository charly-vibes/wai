use serde::Serialize;

use crate::config::CONFIG_DIR;

#[derive(Debug, Serialize)]
pub struct Suggestion {
    pub label: String,
    pub command: String,
}

#[derive(Debug, Serialize)]
pub struct WelcomePayload {
    pub welcome: String,
    pub project_detected: bool,
    pub suggestions: Vec<Suggestion>,
    pub help_hint: String,
}

#[derive(Debug, Serialize)]
pub struct InitPayload {
    pub project_name: String,
    pub already_initialized: bool,
    pub detected_plugins: Vec<String>,
    pub suggestions: Vec<Suggestion>,
}

#[derive(Debug, Serialize)]
pub struct StatusPlugin {
    pub name: String,
    pub status: String,
    pub detected: bool,
}

#[derive(Debug, Serialize)]
pub struct StatusProject {
    pub name: String,
    pub phase: String,
}

#[derive(Debug, Serialize)]
pub struct StatusPipelineActive {
    pub name: String,
    pub step: usize,
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct StatusPipelineAvailable {
    pub name: String,
    pub description: Option<String>,
    pub steps: usize,
}

#[derive(Debug, Serialize)]
pub struct StatusPipeline {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<StatusPipelineActive>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub available: Vec<StatusPipelineAvailable>,
}

#[derive(Debug, Serialize)]
pub struct StatusPayload {
    pub project_root: String,
    pub projects: Vec<StatusProject>,
    pub plugins: Vec<StatusPlugin>,
    pub hook_outputs: Vec<HookOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub openspec: Option<StatusOpenSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pipeline: Option<StatusPipeline>,
    pub suggestions: Vec<Suggestion>,
}

#[derive(Debug, Serialize)]
pub struct StatusOpenSpec {
    pub specs: Vec<String>,
    pub changes: Vec<StatusChange>,
}

#[derive(Debug, Serialize)]
pub struct StatusChange {
    pub name: String,
    pub done: usize,
    pub total: usize,
    pub sections: Vec<StatusChangeSection>,
}

#[derive(Debug, Serialize)]
pub struct StatusChangeSection {
    pub name: String,
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct HookOutput {
    pub label: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub path: String,
    pub line_number: usize,
    pub line: String,
    pub context: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct SearchPayload {
    pub query: String,
    pub results: Vec<SearchResult>,
}

#[derive(Debug, Serialize)]
pub struct TimelineEntry {
    pub date: String,
    #[serde(rename = "type")]
    pub artifact_type: String,
    pub title: String,
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct TimelinePayload {
    pub project: String,
    pub entries: Vec<TimelineEntry>,
}

#[derive(Debug, Serialize)]
pub struct PluginListItem {
    pub name: String,
    pub description: String,
    pub status: String,
    pub detected: bool,
    pub detector: Option<PluginDetector>,
    pub commands: Vec<PluginCommandInfo>,
    pub hooks: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct PluginDetector {
    pub detector_type: String,
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct PluginCommandInfo {
    pub name: String,
    pub description: String,
    pub read_only: bool,
}

#[derive(Debug, Serialize)]
pub struct ShowEntry {
    pub name: String,
    pub phase: Option<String>,
    pub artifact_count: usize,
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct ShowPayload {
    pub projects: Vec<ShowEntry>,
    pub areas: Vec<ShowEntry>,
    pub resources: Vec<ShowEntry>,
    pub archives: Vec<ShowEntry>,
}

#[derive(Debug, Serialize)]
pub struct ShowItemPayload {
    pub name: String,
    pub category: String,
    pub phase: Option<String>,
    pub path: String,
    pub contents: Vec<ShowItemEntry>,
}

#[derive(Debug, Serialize)]
pub struct ShowItemEntry {
    pub name: String,
    pub kind: String,
    pub item_count: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct BeadsSummary {
    pub open: u64,
    pub ready: u64,
}

#[derive(Debug, Serialize)]
pub struct OpenspecEntry {
    pub name: String,
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct PrimePayload {
    pub project: Option<String>,
    pub phase: Option<String>,
    pub resume: bool,
    pub handoff_summary: Option<String>,
    pub next_steps: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plans: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prior_context: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beads: Option<BeadsSummary>,
    pub openspec: Vec<OpenspecEntry>,
    /// Active mid-flight pipeline run to adopt (wai-vx02.1) — same shape as
    /// `wai pipeline current --json` so consumers share the parser.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pipeline: Option<PipelineCurrentPayload>,
    /// Global patterns (~/.wai/resources/patterns/*.md) as "name — heading"
    /// lines (wai-gkk3) so repo-session agents discover user-level canon.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub global_patterns: Vec<String>,
    /// Cross-agent collision warnings (wai-76dq): agent-provenance stash
    /// entries and unexpired agent lock-files. Empty (absent) when green.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub collision_warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct PipelineCurrentPayload {
    pub active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pipeline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<PipelineCurrentStep>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate_summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_command: Option<String>,
    /// Epic run tree (wai-vx02.3): present only when the active run is an
    /// epic parent run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub epic: Option<EpicTreePayload>,
    /// Disclosed gate bypasses recorded in this run's ledger (wai-giqg):
    /// count of entries. Absent when zero.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bypass_count: Option<usize>,
    /// Reason of the most recent bypass. Present only when count > 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_bypass_reason: Option<String>,
    /// DEGRADED run marker reason (EGRP G9, wai-vqd8.30): TypeSafe
    /// verification was unavailable for this run; a degraded run counts as
    /// unverified. Absent when the run is not degraded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub degraded: Option<String>,
}

/// Epic run tree (wai-vx02.3): a parent run's epic id and its children.
#[derive(Debug, Serialize)]
pub struct EpicTreePayload {
    pub epic: String,
    pub children: Vec<ChildRunNode>,
}

/// One node of the epic run tree: a child issue and its run, if started.
#[derive(Debug, Serialize)]
pub struct ChildRunNode {
    pub issue: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    pub mid_flight: bool,
    /// True when the child run is terminal AND has a recorded handoff
    /// artifact (wai-vx02.5).
    pub handoff_ready: bool,
    /// Project-root-relative path of the recorded handoff artifact.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handoff_artifact: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PipelineCurrentStep {
    pub index: usize,
    pub total: usize,
    pub id: String,
    pub prompt: String,
}

#[allow(dead_code)]
pub fn sanitize_path(path: &std::path::Path, project_root: &std::path::Path) -> String {
    if let Ok(relative) = path.strip_prefix(project_root) {
        let root = std::path::Path::new(CONFIG_DIR);
        if let Ok(rel_to_wai) = relative.strip_prefix(root) {
            return rel_to_wai.display().to_string();
        }
        return relative.display().to_string();
    }
    path.display().to_string()
}
