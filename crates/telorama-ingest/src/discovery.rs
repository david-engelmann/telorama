//! Bounded offline discovery of local AI agent session transcripts.
//!
//! Scans the local directories written by Claude Code
//! (`~/.claude/projects/*/*.jsonl`) and Codex CLI
//! (`~/.codex/sessions/**/rollout-*.jsonl`) using an iterative,
//! depth-bounded walk so users can list or open recent sessions without
//! manually typing UUID filenames.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

const MAX_SCAN_DEPTH: usize = 8;
const MAX_VISITED_ENTRIES: usize = 10_000;

/// Harness family that wrote a discovered local transcript file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionSourceKind {
    /// Claude Code native JSONL project transcript (`~/.claude/projects`).
    ClaudeCode,
    /// Codex CLI native rollout JSONL transcript (`~/.codex/sessions`).
    Codex,
}

impl SessionSourceKind {
    /// Returns the `telorama-ingest` dialect identifier for this source.
    pub fn dialect(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude_code_jsonl",
            Self::Codex => "codex_jsonl",
        }
    }

    /// Returns a human-readable harness label.
    pub fn label(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
        }
    }
}

/// Root directory and harness kind to scan for local agent transcripts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSessionRoot {
    /// Expected harness format inside this root directory.
    pub kind: SessionSourceKind,
    /// Directory path to walk.
    pub path: PathBuf,
}

/// Metadata for one discovered local agent session transcript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalSession {
    /// Absolute or root-relative path to the `.jsonl` file.
    pub path: PathBuf,
    /// Detected or expected dialect (`claude_code_jsonl` or `codex_jsonl`).
    pub dialect: String,
    /// Harness family that wrote the file.
    pub source: SessionSourceKind,
    /// Session identifier derived from the transcript filename stem.
    pub session_id: String,
    /// Parent project directory name for Claude Code project transcripts, if present.
    pub project: Option<String>,
    /// File size in bytes.
    pub size_bytes: u64,
    /// File modification timestamp in whole seconds since the Unix epoch (`0` if unavailable).
    pub modified_unix_secs: u64,
}

/// Returns the default local session roots under the current user's home directory.
///
/// Inspects `HOME` and falls back to `USERPROFILE`, returning roots for
/// `~/.claude/projects` and `~/.codex/sessions` regardless of whether
/// either directory currently exists on disk.
pub fn default_session_roots() -> Vec<LocalSessionRoot> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|v| !v.is_empty());
    let Some(home) = home else {
        return Vec::new();
    };
    let home_path = PathBuf::from(home);
    vec![
        LocalSessionRoot {
            kind: SessionSourceKind::ClaudeCode,
            path: home_path.join(".claude").join("projects"),
        },
        LocalSessionRoot {
            kind: SessionSourceKind::Codex,
            path: home_path.join(".codex").join("sessions"),
        },
    ]
}

fn modified_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn claude_project_name(root: &Path, file_path: &Path) -> Option<String> {
    let parent = file_path.parent()?;
    if parent == root {
        return None;
    }
    parent
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn matches_root_file(kind: SessionSourceKind, file_name: &str) -> bool {
    if !file_name.ends_with(".jsonl") {
        return false;
    }
    match kind {
        SessionSourceKind::ClaudeCode => !file_name.starts_with("agent-"),
        SessionSourceKind::Codex => file_name.starts_with("rollout-"),
    }
}

/// Discovers non-empty local session transcripts under `roots`.
///
/// Walks each root iteratively up to depth 8 and at most 10,000 visited
/// directory entries per root, skipping symlinks, unreadable paths, empty
/// files, and Claude Code `subagents/` / `agent-*.jsonl` sidecar logs.
/// Results are deduplicated by canonical path and sorted newest-first by
/// modification time, breaking ties deterministically by path.
pub fn discover_local_sessions(roots: &[LocalSessionRoot]) -> Vec<LocalSession> {
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut sessions: Vec<LocalSession> = Vec::new();

    for root in roots {
        if !root.path.is_dir() {
            continue;
        }
        let mut stack: Vec<(PathBuf, usize)> = vec![(root.path.clone(), 0)];
        let mut visited: usize = 0;

        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries {
                if visited >= MAX_VISITED_ENTRIES {
                    break;
                }
                visited += 1;

                let Ok(entry) = entry else {
                    continue;
                };
                let path = entry.path();
                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    continue;
                };
                let file_type = meta.file_type();
                if file_type.is_symlink() {
                    continue;
                }

                let file_name = entry.file_name();
                let name = file_name.to_string_lossy();
                if file_type.is_dir() {
                    if root.kind == SessionSourceKind::ClaudeCode && name == "subagents" {
                        continue;
                    }
                    if depth < MAX_SCAN_DEPTH {
                        stack.push((path, depth + 1));
                    }
                    continue;
                }

                if !file_type.is_file() || meta.len() == 0 || !matches_root_file(root.kind, &name) {
                    continue;
                }

                let dedup_key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                if !seen.insert(dedup_key) {
                    continue;
                }

                let session_id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("session")
                    .to_string();
                let project = if root.kind == SessionSourceKind::ClaudeCode {
                    claude_project_name(&root.path, &path)
                } else {
                    None
                };

                sessions.push(LocalSession {
                    path,
                    dialect: root.kind.dialect().to_string(),
                    source: root.kind,
                    session_id,
                    project,
                    size_bytes: meta.len(),
                    modified_unix_secs: modified_secs(&meta),
                });
            }
        }
    }

    sessions.sort_by(|a, b| {
        Reverse(a.modified_unix_secs)
            .cmp(&Reverse(b.modified_unix_secs))
            .then_with(|| a.path.cmp(&b.path))
    });
    sessions
}
