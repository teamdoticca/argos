mod cargo_ws;
mod document;
mod dotnet;
pub mod filesystem;
mod git_submodules;
mod golang;
mod gradle;
mod maven;
mod nested_npm;
mod npm;
mod ops;
mod os_artifacts;
mod php;
mod pnpm;
mod python;
mod walk;
mod workspace_file;

pub use filesystem::{discover_filesystem_root, FilesystemDiscovery, SymlinkPolicy};

use crate::model::{TopologyResult, WorkspaceNode};
use crate::path_identity::{detect_case_sensitivity, PathIdentity};
use crate::Result;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Exact file names read by topology providers.
const TOPOLOGY_MANIFEST_NAMES: &[&str] = &[
    "package.json",
    "package.yaml",
    "package.json5",
    "pnpm-workspace.yaml",
    "Cargo.toml",
    ".workspace",
    ".gitmodules",
    "go.mod",
    "go.work",
    "pom.xml",
    "composer.json",
    "pyproject.toml",
    "Pipfile",
    "settings.gradle",
    "settings.gradle.kts",
    "build.gradle",
    "build.gradle.kts",
    "azure.yaml",
    "azure.yml",
];

/// Whether a change to a file with this name can change the discovered topology.
/// Single source for watch hints; covers every provider's manifest.
pub fn is_topology_manifest(file_name: &str) -> bool {
    if TOPOLOGY_MANIFEST_NAMES.contains(&file_name) {
        return true;
    }
    let lower = file_name.to_ascii_lowercase();
    let ext = std::path::Path::new(&lower)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    matches!(ext, "csproj" | "sln" | "bicep")
        || ops::is_dockerfile_name(file_name)
        || ops::is_compose_name(file_name)
}

pub(crate) fn blank_identity() -> PathIdentity {
    PathIdentity {
        key: String::new(),
        display: String::new(),
    }
}

pub(crate) fn ops_compose_build_contexts(compose_file: &Path) -> Vec<String> {
    ops::compose_build_contexts(compose_file)
}

pub fn discover_topology(root: &Path) -> Result<TopologyResult> {
    let mut nodes: Vec<WorkspaceNode> = Vec::new();
    let mut issues: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    let case_sensitive = detect_case_sensitivity(root);
    let tree = walk::Tree::collect(root);

    let mut accept = |found: Result<Vec<WorkspaceNode>>,
                      manifest: &str,
                      nodes: &mut Vec<WorkspaceNode>,
                      issues: &mut Vec<String>| {
        let found = match found {
            Ok(found) => found,
            Err(e) => {
                // A broken manifest skips its provider; discovery continues degraded.
                issues.push(format!("manifest-error:{manifest}: {e}"));
                return;
            }
        };
        for mut node in found {
            if node.path_identity.key.is_empty() {
                node.path_identity = PathIdentity::from_path(&node.root, case_sensitive);
            }
            if seen.insert(node.path_identity.key.clone()) {
                nodes.push(node);
            }
        }
    };

    accept(
        pnpm::discover(root, &tree),
        "pnpm-workspace.yaml",
        &mut nodes,
        &mut issues,
    );
    accept(
        npm::discover(root, &tree),
        "package.json",
        &mut nodes,
        &mut issues,
    );
    accept(
        nested_npm::discover(root, &tree),
        "package.json",
        &mut nodes,
        &mut issues,
    );
    accept(
        cargo_ws::discover(root),
        "Cargo.toml",
        &mut nodes,
        &mut issues,
    );
    accept(dotnet::discover(&tree), "*.sln", &mut nodes, &mut issues);
    accept(
        php::discover(&tree),
        "composer.json",
        &mut nodes,
        &mut issues,
    );
    accept(
        python::discover(&tree),
        "pyproject.toml",
        &mut nodes,
        &mut issues,
    );
    accept(golang::discover(&tree), "go.mod", &mut nodes, &mut issues);
    accept(
        gradle::discover(&tree),
        "build.gradle",
        &mut nodes,
        &mut issues,
    );
    accept(maven::discover(&tree), "pom.xml", &mut nodes, &mut issues);
    accept(
        git_submodules::discover(root),
        ".gitmodules",
        &mut nodes,
        &mut issues,
    );
    accept(
        workspace_file::discover(root),
        ".workspace",
        &mut nodes,
        &mut issues,
    );
    accept(ops::discover(&tree), "ops", &mut nodes, &mut issues);
    // document-root / guidance-path need the package topology for dedupe.
    let documents = document::discover(root, &nodes);
    accept(documents, "documents", &mut nodes, &mut issues);
    accept(
        os_artifacts::discover(root),
        "os-artifacts",
        &mut nodes,
        &mut issues,
    );

    let has_topology = nodes
        .iter()
        .any(|n| !matches!(n.kind, crate::model::NodeKind::OsArtifact));
    if !has_topology {
        // Last-resort heuristic: root package/cargo/.csproj/.sln markers only.
        let root_csproj = std::fs::read_dir(root)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                e.path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| {
                        x.eq_ignore_ascii_case("csproj") || x.eq_ignore_ascii_case("sln")
                    })
            });
        if root.join("package.json").is_file() || root.join("Cargo.toml").is_file() || root_csproj {
            let mut node = WorkspaceNode {
                id: root
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "root".into()),
                kind: crate::model::NodeKind::Package,
                root: root.to_path_buf(),
                path_identity: blank_identity(),
                source: crate::model::DiscoverySource {
                    provider: "heuristic".into(),
                    manifest: "root".into(),
                },
                confidence: crate::model::Confidence::Medium,
            };
            if node.path_identity.key.is_empty() {
                node.path_identity = PathIdentity::from_path(&node.root, case_sensitive);
            }
            let key = node.path_identity.key.clone();
            if seen.insert(key) {
                nodes.push(node);
            }
        }
    }

    let has_topology = nodes
        .iter()
        .any(|n| !matches!(n.kind, crate::model::NodeKind::OsArtifact));
    if !has_topology {
        // Explicit documented fallback — never leave Open with silent empty topology.
        // Planner may emit package-root "." watch; ignore engine still applies.
        let mut node = WorkspaceNode {
            id: "workspace-root".into(),
            kind: crate::model::NodeKind::Package,
            root: root.to_path_buf(),
            path_identity: blank_identity(),
            source: crate::model::DiscoverySource {
                provider: "fallback-root".into(),
                manifest: "none".into(),
            },
            confidence: crate::model::Confidence::Low,
        };
        node.path_identity = PathIdentity::from_path(&node.root, case_sensitive);
        let key = node.path_identity.key.clone();
        if seen.insert(key) {
            nodes.push(node);
        }
    }

    disambiguate_ids(root, case_sensitive, &mut nodes);
    Ok(TopologyResult { nodes, issues })
}

/// Keep IDs that are unique; give every node of a colliding ID its root-relative path
/// (`apps/web`), or its display path when it lives outside the root.
fn disambiguate_ids(root: &Path, case_sensitive: bool, nodes: &mut [WorkspaceNode]) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for node in nodes.iter() {
        *counts.entry(node.id.clone()).or_default() += 1;
    }
    let root_display = PathIdentity::from_path(root, case_sensitive).display;
    let root_display = root_display.trim_end_matches('/');
    for node in nodes.iter_mut() {
        if counts.get(&node.id).copied().unwrap_or(0) < 2 {
            continue;
        }
        let display = &node.path_identity.display;
        match display.strip_prefix(root_display) {
            Some("") => {}
            Some(rest) if rest.starts_with('/') => node.id = rest[1..].to_string(),
            _ => node.id = display.clone(),
        }
    }
}
