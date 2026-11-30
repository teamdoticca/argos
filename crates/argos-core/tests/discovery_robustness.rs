//! m30 regression tests: unique node IDs, degraded discovery on malformed manifests,
//! workspace glob semantics, topology-manifest classification and the case probe.

use argos_core::{
    detect_case_sensitivity, discover_topology, is_topology_manifest, OpenOptions, SnapshotState,
    Workspace,
};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn colliding_directory_names_get_root_relative_ids() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        &root.join("pnpm-workspace.yaml"),
        "packages:\n  - apps/*\n  - packages/*\n",
    );
    write(&root.join("apps/web/package.json"), "{}");
    write(&root.join("packages/web/package.json"), "{}");
    write(&root.join("packages/api/package.json"), "{}");

    let ws = Workspace::open(root, OpenOptions::default()).unwrap();
    let snap = ws.current_snapshot();
    let ids: Vec<&str> = snap.model.nodes.iter().map(|n| n.id.as_str()).collect();
    let unique: HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(ids.len(), unique.len(), "duplicate ids: {ids:?}");
    assert!(unique.contains("apps/web"), "got {ids:?}");
    assert!(unique.contains("packages/web"), "got {ids:?}");
    assert!(
        unique.contains("api"),
        "unique names keep their id: {ids:?}"
    );

    let scope_ids: HashSet<&str> = snap
        .planning
        .scopes
        .iter()
        .map(|s| s.package.as_str())
        .collect();
    assert!(scope_ids.contains("apps/web") && scope_ids.contains("packages/web"));
}

#[test]
fn malformed_manifests_degrade_instead_of_failing_open() {
    let cases: &[(&str, &str)] = &[
        ("package.json", "{ not json"),
        ("pnpm-workspace.yaml", "packages: [unclosed"),
        ("Cargo.toml", "[workspace\nmembers = "),
        (".workspace", "{ broken"),
        ("App.sln", ""),
    ];
    for (name, content) in cases {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(&root.join(name), content);
        write(&root.join("libs/good/package.json"), "{}");
        if *name == "App.sln" {
            // An unreadable solution: a directory with the .sln name cannot be read as text.
            fs::remove_file(root.join(name)).unwrap();
            fs::create_dir_all(root.join(name)).unwrap();
        }

        let ws = Workspace::open(root, OpenOptions::default())
            .unwrap_or_else(|e| panic!("{name}: open must not fail: {e}"));
        let snap = ws.current_snapshot();
        assert!(
            snap.model.nodes.iter().any(|n| n.id == "good"),
            "{name}: other providers still run"
        );
        if *name != "App.sln" {
            assert_eq!(snap.identity.state, SnapshotState::Degraded, "{name}");
            assert!(
                snap.planning
                    .coverage
                    .notes
                    .iter()
                    .any(|n| n.starts_with("manifest-error:") && n.contains(name)),
                "{name}: notes {:?}",
                snap.planning.coverage.notes
            );
        }
        // Rebuild keeps working too.
        ws.rebuild_snapshot()
            .unwrap_or_else(|e| panic!("{name}: rebuild must not fail: {e}"));
    }
}

#[test]
fn workspace_globs_support_double_star_negation_and_require_manifests() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        &root.join("pnpm-workspace.yaml"),
        "packages:\n  - \"packages/**\"\n  - \"!packages/legacy/**\"\n  - tools/cli\n",
    );
    write(&root.join("packages/a/package.json"), "{}");
    write(&root.join("packages/group/b/package.yaml"), "name: b\n");
    write(&root.join("packages/legacy/c/package.json"), "{}");
    fs::create_dir_all(root.join("packages/notes")).unwrap();
    fs::create_dir_all(root.join("tools/cli")).unwrap();

    let topo = discover_topology(root).unwrap();
    let pnpm: HashSet<String> = topo
        .nodes
        .iter()
        .filter(|n| n.source.provider == "pnpm")
        .map(|n| n.root.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    assert!(pnpm.contains("a"), "got {pnpm:?}");
    assert!(pnpm.contains("b"), "nested ** match: {pnpm:?}");
    assert!(!pnpm.contains("c"), "negated: {pnpm:?}");
    assert!(
        !pnpm.contains("notes"),
        "glob match needs a manifest: {pnpm:?}"
    );
    assert!(pnpm.contains("cli"), "exact paths stay exact: {pnpm:?}");
    assert!(
        topo.nodes.iter().all(|n| !n.root.ends_with("notes")),
        "manifest-less folder is not a node"
    );
}

#[test]
fn topology_manifest_names_cover_every_provider() {
    for name in [
        "package.json",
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
        "settings.gradle.kts",
        "build.gradle",
        "App.csproj",
        "App.sln",
        "docker-compose.yml",
        "compose.yaml",
        "azure.yaml",
        "Dockerfile",
        "main.bicep",
    ] {
        assert!(is_topology_manifest(name), "{name}");
    }
    for name in ["index.ts", "README.md", "tsconfig.json", "notes.txt"] {
        assert!(!is_topology_manifest(name), "{name}");
    }
}

#[test]
fn case_probe_does_not_write_into_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Repo");
    write(&root.join("package.json"), "{}");
    let before: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    let sensitive = detect_case_sensitivity(&root);
    let after: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(before, after, "probe must not leave files behind");

    // Ground truth: does the flipped-case root name resolve on this volume?
    let flipped = dir.path().join("rEPO");
    assert_eq!(
        sensitive,
        !flipped.exists(),
        "probe disagrees with the volume"
    );
}
