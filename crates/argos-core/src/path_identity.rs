use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema, ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PathSemantics {
    pub case_sensitive: bool,
    pub follows_symlinks: bool,
    /// Mirrors open `symlinkMode` (`follow` | `nofollow` | `followConfined`). Additive.
    #[serde(default = "default_symlink_policy")]
    pub symlink_policy: String,
}

fn default_symlink_policy() -> String {
    "follow".into()
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema, ts_rs::TS))]
pub struct PathIdentity {
    /// Canonical absolute path string used for equality.
    pub key: String,
    pub display: String,
}

impl PathIdentity {
    pub fn from_path(path: &Path, case_sensitive: bool) -> Self {
        let canonical = canonicalize_lossy(path);
        let display = canonical.to_string_lossy().replace('\\', "/");
        let key = if case_sensitive {
            display.clone()
        } else {
            display.to_lowercase()
        };
        Self { key, display }
    }

    pub fn equals(&self, other: &PathIdentity) -> bool {
        self.key == other.key
    }
}

/// Whether paths under `root` are case-sensitive. Never writes to disk.
///
/// Flips the case of the root's own name (or of an entry inside it) and checks whether the
/// flipped path resolves to the same file. Falls back to the platform default (Windows and
/// macOS insensitive, others sensitive) when nothing can be probed.
pub fn detect_case_sensitivity(root: &Path) -> bool {
    let default = !(cfg!(windows) || cfg!(target_os = "macos"));
    if cfg!(windows) {
        // NTFS per-directory case sensitivity is rare; keep the documented default.
        return false;
    }
    probe_case_sensitive(root).unwrap_or(default)
}

fn probe_case_sensitive(root: &Path) -> Option<bool> {
    let root = canonicalize_lossy(root);
    let mut candidates: Vec<PathBuf> = vec![root.clone()];
    if let Ok(rd) = std::fs::read_dir(&root) {
        candidates.extend(rd.flatten().take(64).map(|e| e.path()));
    }
    for original in candidates {
        let Some(name) = original.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let flipped: String = name
            .chars()
            .map(|c| {
                if c.is_lowercase() {
                    c.to_uppercase().next().unwrap_or(c)
                } else {
                    c.to_lowercase().next().unwrap_or(c)
                }
            })
            .collect();
        if flipped == name {
            continue;
        }
        let Some(parent) = original.parent() else {
            continue;
        };
        let other = parent.join(&flipped);
        return Some(match std::fs::metadata(&other) {
            Ok(meta) => !same_file(&original, &meta),
            Err(_) => true,
        });
    }
    None
}

#[cfg(unix)]
fn same_file(original: &Path, other: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(original).is_ok_and(|m| m.dev() == other.dev() && m.ino() == other.ino())
}

#[cfg(not(unix))]
fn same_file(original: &Path, other: &std::fs::Metadata) -> bool {
    std::fs::metadata(original)
        .is_ok_and(|m| m.len() == other.len() && m.is_dir() == other.is_dir())
}

pub fn canonicalize_lossy(path: &Path) -> PathBuf {
    if let Ok(c) = path.canonicalize() {
        return strip_verbatim(c);
    }
    // Missing paths (deleted files, not-yet-created entries): canonicalize the deepest
    // existing ancestor and re-append the remainder, so short names (Windows 8.3) and
    // symlinked prefixes (macOS /var -> /private/var) resolve like existing siblings.
    let normalized = normalize_lexically(path);
    let mut remainder = Vec::new();
    let mut cursor = normalized.as_path();
    while let Some(parent) = cursor.parent() {
        if let Some(name) = cursor.file_name() {
            remainder.push(name.to_os_string());
        }
        if let Ok(c) = parent.canonicalize() {
            let mut out = strip_verbatim(c);
            for name in remainder.iter().rev() {
                out.push(name);
            }
            return out;
        }
        cursor = parent;
    }
    normalized
}

/// Strip the Windows `\\?\` prefix for stable display.
fn strip_verbatim(c: PathBuf) -> PathBuf {
    let s = c.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        return PathBuf::from(stripped);
    }
    c
}

fn normalize_lexically(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn classify_symlink(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() {
        Some("symlink".into())
    } else {
        None
    }
}

/// True when `candidate` is the registered root or a strict descendant, using
/// canonical path identities and a path-component boundary (not a bare string prefix).
pub fn is_path_within_root(candidate: &Path, root: &Path, case_sensitive: bool) -> bool {
    let cand = PathIdentity::from_path(candidate, case_sensitive);
    let root_id = PathIdentity::from_path(root, case_sensitive);
    if cand.key == root_id.key {
        return true;
    }
    let root_key = root_id.key.trim_end_matches('/');
    cand.key.starts_with(&format!("{root_key}/"))
}

#[cfg(windows)]
pub fn is_junction_or_reparse(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

#[cfg(not(windows))]
pub fn is_junction_or_reparse(_path: &Path) -> bool {
    false
}
