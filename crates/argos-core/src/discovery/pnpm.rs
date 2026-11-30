use crate::model::{Confidence, DiscoverySource, NodeKind, WorkspaceNode};
use crate::Result;
use std::path::{Path, PathBuf};

pub fn discover(root: &Path, tree: &super::walk::Tree) -> Result<Vec<WorkspaceNode>> {
    let path = root.join("pnpm-workspace.yaml");
    if !path.is_file() {
        return Ok(vec![]);
    }
    let text = std::fs::read_to_string(&path)?;
    let value: serde_norway::Value = serde_norway::from_str(&text)
        .map_err(|e| crate::ArgosError::Parse(format!("pnpm-workspace.yaml: {e}")))?;
    let Some(packages) = value.get("packages").and_then(|v| v.as_sequence()) else {
        return Ok(vec![]);
    };

    let patterns: Vec<String> = packages
        .iter()
        .filter_map(|p| p.as_str().map(str::to_string))
        .collect();
    let mut out = Vec::new();
    for dir in expand_workspace_globs(root, tree, &patterns) {
        let id = super::walk::dir_id(&dir, "pnpm-package");
        out.push(WorkspaceNode {
            id,
            kind: NodeKind::Package,
            root: dir,
            path_identity: crate::discovery::blank_identity(),
            source: DiscoverySource {
                provider: "pnpm".into(),
                manifest: "pnpm-workspace.yaml".into(),
            },
            confidence: Confidence::High,
        });
    }
    Ok(out)
}

/// Package manifests that make a glob-matched directory a workspace package.
const PACKAGE_MANIFESTS: &[&str] = &["package.json", "package.yaml", "package.json5"];

/// Expand npm/yarn/pnpm workspace patterns against the shared tree walk.
///
/// Exact paths stay exact. Glob patterns (`*`, `**`, `?`, `[...]`, `{...}`) match
/// root-relative directories and count only when the directory holds a package manifest.
/// `!pattern` entries subtract matches. Results keep pattern order without duplicates.
pub(crate) fn expand_workspace_globs(
    root: &Path,
    tree: &super::walk::Tree,
    patterns: &[String],
) -> Vec<PathBuf> {
    let normalize = |p: &str| {
        p.trim()
            .trim_start_matches("./")
            .trim_end_matches('/')
            .to_string()
    };
    let mut negations = globset::GlobSetBuilder::new();
    for pattern in patterns {
        if let Some(neg) = pattern.trim().strip_prefix('!') {
            if let Ok(glob) = build_glob(&normalize(neg)) {
                negations.add(glob);
            }
        }
    }
    let negations = negations
        .build()
        .unwrap_or_else(|_| globset::GlobSet::empty());
    let rel_of = |dir: &Path| {
        dir.strip_prefix(root)
            .ok()
            .map(|r| r.to_string_lossy().replace('\\', "/"))
    };

    let mut out: Vec<PathBuf> = Vec::new();
    for pattern in patterns {
        if pattern.trim().starts_with('!') {
            continue;
        }
        let pattern = normalize(pattern);
        if pattern.is_empty() {
            continue;
        }
        let is_glob = pattern.contains(['*', '?', '[', '{']);
        if !is_glob {
            let dir = root.join(&pattern);
            if dir.is_dir() && !negations.is_match(&pattern) && !out.contains(&dir) {
                out.push(dir);
            }
            continue;
        }
        let Ok(glob) = build_glob(&pattern) else {
            continue;
        };
        let matcher = glob.compile_matcher();
        for dir in &tree.dirs {
            let Some(rel) = rel_of(dir) else {
                continue;
            };
            if rel.is_empty() || !matcher.is_match(&rel) || negations.is_match(&rel) {
                continue;
            }
            if !PACKAGE_MANIFESTS.iter().any(|m| dir.join(m).is_file()) {
                continue;
            }
            if !out.contains(dir) {
                out.push(dir.clone());
            }
        }
    }
    out
}

fn build_glob(pattern: &str) -> std::result::Result<globset::Glob, globset::Error> {
    globset::GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
}
