use chrono::Utc;
use genesis::digest::{Digest, DigestAlgo, DigestError};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Serialize, Deserialize)]
pub struct FreshnessSidecar {
    pub artifact: String,
    pub verified_at: String,
    pub tracked: Vec<TrackedEntry>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackedEntry {
    pub path: String,
    pub mtime: u64,
    pub hash: Digest,
}

pub fn write_sidecar(
    artifact_path: &Path,
    repo_root: &Path,
    tracks: &[String],
) -> Result<(), DigestError> {
    let mut entries = Vec::new();
    for track in tracks {
        let abs = repo_root.join(track);
        if abs.exists() {
            entries.push(TrackedEntry {
                path: track.clone(),
                mtime: mtime_secs(&abs),
                hash: hash_file(&abs)?,
            });
        } else {
            // Placeholder for a missing file: is_stale checks existence before
            // comparing hashes, so this digest is never used for staleness.
            entries.push(TrackedEntry {
                path: track.clone(),
                mtime: 0,
                hash: digest_of_hex(sha256_hex(b""))?,
            });
        }
    }

    let sidecar = FreshnessSidecar {
        artifact: artifact_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        verified_at: Utc::now().to_rfc3339(),
        tracked: entries,
    };

    let sidecar_path = sidecar_path_for(artifact_path);
    if let Ok(toml_str) = toml::to_string(&sidecar) {
        let _ = fs::write(sidecar_path, toml_str);
    }
    Ok(())
}

pub fn read_sidecar(artifact_path: &Path) -> Option<FreshnessSidecar> {
    let path = sidecar_path_for(artifact_path);
    let content = fs::read_to_string(path).ok()?;
    toml::from_str(&content).ok()
}

pub fn sidecar_path_for(artifact_path: &Path) -> PathBuf {
    let stem = artifact_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    artifact_path
        .parent()
        .unwrap_or(Path::new("."))
        .join(format!("{}.fresh.lock", stem))
}

pub fn is_stale(repo_root: &Path, sidecar: &FreshnessSidecar) -> (bool, Vec<String>) {
    let mut changed = Vec::new();
    for entry in &sidecar.tracked {
        let abs = repo_root.join(&entry.path);
        if !abs.exists() {
            changed.push(entry.path.clone());
            continue;
        }
        // A digest we could not compute counts as changed (fail closed).
        if !hash_file(&abs).is_ok_and(|h| h == entry.hash) {
            changed.push(entry.path.clone());
        }
    }
    (!changed.is_empty(), changed)
}

fn mtime_secs(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sha256_hex(content: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content);
    format!("{:x}", hasher.finalize())
}

fn digest_of_hex(hex: String) -> Result<Digest, DigestError> {
    Digest::new(DigestAlgo::Sha256, &hex)
}

fn hash_file(path: &Path) -> Result<Digest, DigestError> {
    let content = fs::read(path).unwrap_or_default();
    let normalized: Vec<u8> = content
        .split(|&b| b == b'\r')
        .flat_map(|chunk| chunk.iter().copied())
        .collect();
    digest_of_hex(sha256_hex(&normalized))
}

// ── Frontmatter parsing ───────────────────────────────────────────────────────

pub fn parse_tracks_from_frontmatter(content: &str) -> Vec<String> {
    let content = content.trim_start();
    if !content.starts_with("---") {
        return vec![];
    }
    let rest = &content[3..];
    let end = match rest.find("\n---") {
        Some(i) => i,
        None => return vec![],
    };
    parse_tracks_yaml(&rest[..end])
}

fn parse_tracks_yaml(frontmatter: &str) -> Vec<String> {
    let mut in_tracks = false;
    let mut tracks = Vec::new();

    for line in frontmatter.lines() {
        if line.trim_start().starts_with("tracks:") {
            let after_colon = line.trim_start().trim_start_matches("tracks:").trim();
            if after_colon.starts_with('[') {
                let inner = after_colon.trim_matches(|c| c == '[' || c == ']');
                tracks = inner
                    .split(',')
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                return tracks;
            }
            in_tracks = true;
            continue;
        }
        if in_tracks {
            if line.starts_with(' ') || line.starts_with('\t') {
                let item = line.trim().trim_start_matches('-').trim();
                if !item.is_empty() {
                    tracks.push(item.trim_matches('"').to_string());
                }
            } else {
                in_tracks = false;
            }
        }
    }
    tracks
}

// ── Scanner ───────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct FreshnessReport {
    pub stale: Vec<StaleEntry>,
    pub untracked: Vec<String>,
    pub clean: usize,
    pub stale_count: usize,
}

#[derive(Debug, Serialize)]
pub struct StaleEntry {
    pub artifact: String,
    pub decision_point: Option<String>,
    pub changed_paths: Vec<String>,
}

pub fn scan_freshness(project_root: &Path) -> FreshnessReport {
    let projects_dir = project_root.join(".wai/projects");
    let artifact_subdirs = ["research", "design", "plans"];

    let mut stale = Vec::new();
    let mut untracked = Vec::new();
    let mut clean = 0usize;

    let Ok(project_entries) = fs::read_dir(&projects_dir) else {
        return FreshnessReport {
            stale,
            untracked,
            clean,
            stale_count: 0,
        };
    };

    for proj_entry in project_entries.filter_map(|e| e.ok()) {
        let proj_path = proj_entry.path();
        if !proj_path.is_dir() {
            continue;
        }
        for subdir in &artifact_subdirs {
            scan_artifact_dir(
                project_root,
                &proj_path.join(subdir),
                &mut stale,
                &mut untracked,
                &mut clean,
            );
        }
    }

    let stale_count = stale.len();
    FreshnessReport {
        stale,
        untracked,
        clean,
        stale_count,
    }
}

fn scan_artifact_dir(
    project_root: &Path,
    art_dir: &Path,
    stale: &mut Vec<StaleEntry>,
    untracked: &mut Vec<String>,
    clean: &mut usize,
) {
    let Ok(art_entries) = fs::read_dir(art_dir) else {
        return;
    };
    for art_entry in art_entries.filter_map(|e| e.ok()) {
        let path = art_entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if parse_tracks_from_frontmatter(&content).is_empty() {
            continue;
        }
        match read_sidecar(&path) {
            None => untracked.push(path.to_string_lossy().to_string()),
            Some(sc) => classify_stale(project_root, &path, &content, &sc, stale, clean),
        }
    }
}

fn classify_stale(
    project_root: &Path,
    path: &Path,
    content: &str,
    sc: &FreshnessSidecar,
    stale: &mut Vec<StaleEntry>,
    clean: &mut usize,
) {
    let (stale_flag, changed) = is_stale(project_root, sc);
    if stale_flag {
        stale.push(StaleEntry {
            artifact: path.to_string_lossy().to_string(),
            decision_point: parse_decision_point(content),
            changed_paths: changed,
        });
    } else {
        *clean += 1;
    }
}

fn parse_decision_point(content: &str) -> Option<String> {
    let content = content.trim_start();
    if !content.starts_with("---") {
        return None;
    }
    let rest = &content[3..];
    let end = rest.find("\n---")?;
    let frontmatter = &rest[..end];
    for line in frontmatter.lines() {
        if line.trim_start().starts_with("decision_point:") {
            let val = line
                .trim_start()
                .trim_start_matches("decision_point:")
                .trim()
                .trim_matches('"');
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SHA-256 Digest of `content`, built exactly as `hash_file` does.
    fn digest_of(content: &[u8]) -> Digest {
        digest_of_hex(sha256_hex(content))
            .unwrap_or_else(|e| panic!("self-computed hex must validate: {e}"))
    }

    #[test]
    fn digest_serializes_as_algo_hex_string() {
        let entry = TrackedEntry {
            path: "src/lib.rs".to_string(),
            mtime: 0,
            hash: digest_of(b"hello"),
        };
        let toml_str =
            toml::to_string(&entry).unwrap_or_else(|e| panic!("toml serialize failed: {e}"));
        assert!(
            toml_str.contains(&format!("hash = \"sha256:{}\"", entry.hash.hex())),
            "sidecar must carry the uniform algo:hex form, got: {toml_str}"
        );
        let parsed: TrackedEntry =
            toml::from_str(&toml_str).unwrap_or_else(|e| panic!("toml deserialize failed: {e}"));
        assert_eq!(parsed, entry, "Digest must round-trip through serde");
    }

    #[test]
    fn digest_equality_is_algo_and_hex() {
        let a = digest_of(b"same input");
        let b = digest_of(b"same input");
        assert_eq!(a, b, "same input must produce an equal Digest");
        let c = digest_of(b"different input");
        assert_ne!(a, c, "different input must not compare equal");

        // Equality covers both algorithm and digits: the Display form parses
        // back to an equal Digest carrying the Sha256 algorithm.
        let reparsed: Digest = a
            .to_string()
            .parse()
            .unwrap_or_else(|e| panic!("display form must parse: {e}"));
        assert_eq!(a, reparsed);
        assert_eq!(a.algo(), DigestAlgo::Sha256);
    }
}
