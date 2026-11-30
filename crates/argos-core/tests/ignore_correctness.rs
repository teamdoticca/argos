//! m28 regression tests: root-relative ignore evaluation, case folding,
//! gitignore semantics, rule reload and owner boundaries.

use argos_core::{find_owner, IgnoreEngine, OpenOptions, PathFilter, PathFilterSpec, Workspace};
use std::fs;
use std::path::Path;

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn ancestor_directory_named_like_hard_default_does_not_ignore_workspace() {
    let dir = tempfile::tempdir().unwrap();
    for ancestor in [
        "build",
        "dist",
        "target",
        "vendor",
        ".cache",
        "node_modules",
    ] {
        let root = dir.path().join(ancestor).join("repo");
        write(
            &root.join("pnpm-workspace.yaml"),
            "packages:\n  - packages/*\n",
        );
        write(&root.join("packages/app/package.json"), "{}");
        write(&root.join("packages/app/src/index.ts"), "//");

        let ws = Workspace::open(&root, OpenOptions::default()).unwrap();
        assert!(
            !ws.ignore().is_ignored(&root.join("packages/app/src")),
            "ancestor '{ancestor}' must not ignore workspace sources"
        );
        let snap = ws.current_snapshot();
        let scope = snap
            .planning
            .scopes
            .iter()
            .find(|s| s.package == "app")
            .expect("app scope");
        assert!(
            scope.watch.iter().any(|w| w == "src"),
            "ancestor '{ancestor}': expected src watch, got {:?}",
            scope.watch
        );
        // Hard defaults still apply below the root.
        assert!(ws
            .ignore()
            .is_ignored(&root.join("packages/app/node_modules/x/index.js")));
    }
}

#[test]
fn relative_query_paths_are_root_relative() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("package.json"), "{}");
    let engine = IgnoreEngine::build(root, true).unwrap();
    assert!(engine.is_ignored(Path::new("node_modules/a.js")));
    assert!(!engine.is_ignored(Path::new("src/a.ts")));
}

#[test]
fn outside_root_paths_ignore_shared_ancestors() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("build");
    let root = base.join("repo");
    let sibling = base.join("shared");
    write(&root.join("package.json"), "{}");
    write(&sibling.join("src/a.ts"), "//");
    let engine = IgnoreEngine::build(&root, true).unwrap();
    assert!(!engine.is_ignored(&sibling.join("src/a.ts")));
    assert!(engine.is_ignored(&sibling.join("node_modules/a.js")));
}

#[test]
fn hard_defaults_fold_case_on_insensitive_volumes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let insensitive = IgnoreEngine::build(root, false).unwrap();
    assert!(insensitive.is_ignored(&root.join("ios/Pods/X/a.m")));
    assert!(insensitive.is_ignored(&root.join("ios/pods/X/a.m")));
    assert!(insensitive.is_ignored(&root.join("Node_Modules/x.js")));

    let sensitive = IgnoreEngine::build(root, true).unwrap();
    assert!(sensitive.is_ignored(&root.join("ios/Pods/X/a.m")));
    assert!(!sensitive.is_ignored(&root.join("ios/pods/X/a.m")));
}

#[test]
fn gitignore_semantics_anchoring_negation_dirs_and_case() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        &root.join(".gitignore"),
        "/out\n*.LOG\nlogs/\n!keep.LOG\ntmp/*.bin\n",
    );
    fs::create_dir_all(root.join("logs")).unwrap();
    let engine = IgnoreEngine::build(root, false).unwrap();

    // Anchored pattern ignores the root directory and its contents only.
    assert!(engine.is_ignored(&root.join("out")));
    assert!(engine.is_ignored(&root.join("out/a.ts")));
    assert!(!engine.is_ignored(&root.join("src/out/a.ts")));

    // Case folding on insensitive volumes.
    assert!(engine.is_ignored(&root.join("app.LOG")));
    assert!(engine.is_ignored(&root.join("app.log")));

    // Negation re-includes.
    assert!(!engine.is_ignored(&root.join("keep.log")));

    // Directory-only pattern ignores directory contents.
    assert!(engine.is_ignored(&root.join("logs/today.txt")));

    // Pattern with a slash is anchored to the ignore file directory.
    assert!(engine.is_ignored(&root.join("tmp/x.bin")));
    assert!(!engine.is_ignored(&root.join("src/tmp/x.bin")));
}

#[test]
fn nested_gitignore_is_relative_to_its_directory_and_deeper_wins() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join(".gitignore"), "*.gen.ts\n");
    write(
        &root.join("packages/app/.gitignore"),
        "/cache\n!keep.gen.ts\n",
    );
    fs::create_dir_all(root.join("packages/app/cache")).unwrap();
    let engine = IgnoreEngine::build(root, true).unwrap();

    assert!(engine.is_ignored(&root.join("packages/app/cache/x.json")));
    assert!(!engine.is_ignored(&root.join("packages/app/src/cache/x.json")));
    assert!(!engine.is_ignored(&root.join("cache/x.json")));
    assert!(engine.is_ignored(&root.join("packages/app/src/a.gen.ts")));
    assert!(!engine.is_ignored(&root.join("packages/app/keep.gen.ts")));
}

#[test]
fn nested_gitignore_scan_skips_hard_default_directories() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("node_modules/pkg/.gitignore"), "*\n");
    let engine = IgnoreEngine::build(root, true).unwrap();
    assert!(engine
        .rules
        .iter()
        .all(|r| !r.source.contains("node_modules")));
    assert!(!engine.is_ignored(&root.join("src/a.ts")));
}

#[test]
fn explain_reports_original_rule_and_source() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join(".gitignore"), "/out\n");
    let engine = IgnoreEngine::build(root, true).unwrap();
    let rule = engine.explain(&root.join("out/a.ts")).expect("rule");
    assert_eq!(rule.pattern, "/out");
    assert_eq!(rule.source, "gitignore");

    let hard = engine
        .explain(&root.join("node_modules/a.js"))
        .expect("hard");
    assert_eq!(hard.source, "hard-default");
    assert!(engine.explain(&root.join("src/a.ts")).is_none());
}

#[test]
fn rebuild_reloads_ignore_rules_and_bumps_content_version() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        &root.join("pnpm-workspace.yaml"),
        "packages:\n  - packages/*\n",
    );
    write(&root.join("packages/app/package.json"), "{}");
    write(&root.join("packages/app/src/index.ts"), "//");
    write(&root.join("packages/app/generated/a.ts"), "//");

    let ws = Workspace::open(root, OpenOptions::default()).unwrap();
    assert!(!ws
        .ignore()
        .is_ignored(&root.join("packages/app/generated/a.ts")));
    let before = ws.current_snapshot().identity.content_version;

    write(&root.join(".gitignore"), "generated/\n");
    let snap = ws.rebuild_snapshot().unwrap();
    assert!(ws
        .ignore()
        .is_ignored(&root.join("packages/app/generated/a.ts")));
    assert_eq!(snap.identity.content_version, before + 1);
    let scope = snap
        .planning
        .scopes
        .iter()
        .find(|s| s.package == "app")
        .unwrap();
    assert!(!scope.watch.iter().any(|w| w == "generated"));
}

#[test]
fn filesystem_filters_fold_case_on_insensitive_volumes() {
    let spec = PathFilterSpec {
        include: vec!["**/*.FLAC".into()],
        exclude: vec!["Staging/**".into()],
    };
    let insensitive = PathFilter::from_spec(&spec, false).unwrap();
    assert!(insensitive.file_matches("Album/track.flac"));
    assert!(insensitive.file_matches("Album/track.FLAC"));
    assert!(!insensitive.file_matches("staging/a.flac"));
    assert!(!insensitive.should_traverse_dir("staging"));

    let sensitive = PathFilter::from_spec(&spec, true).unwrap();
    assert!(!sensitive.file_matches("Album/track.flac"));
    assert!(sensitive.file_matches("Album/track.FLAC"));
    assert!(sensitive.file_matches("staging/a.FLAC"));
}

#[test]
fn find_owner_respects_component_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        &root.join("pnpm-workspace.yaml"),
        "packages:\n  - packages/app\n",
    );
    write(&root.join("packages/app/package.json"), "{}");
    write(&root.join("packages/app/src/a.ts"), "//");
    write(&root.join("packages/app-admin/src/x.ts"), "//");

    let ws = Workspace::open(root, OpenOptions::default()).unwrap();
    let snap = ws.current_snapshot();
    assert_eq!(
        find_owner(&snap, &root.join("packages/app/src/a.ts")).map(|o| o.node_id),
        Some("app".into())
    );
    let admin = find_owner(&snap, &root.join("packages/app-admin/src/x.ts")).map(|o| o.node_id);
    assert_ne!(admin.as_deref(), Some("app"), "got {admin:?}");
}
