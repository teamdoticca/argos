//! m31: operations both bindings share (options parsing, explain, affected scopes).

use argos_core::{affected_scopes, DomainEvent, FileEventKind, OpenOptions, Workspace};
use std::fs;
use std::path::Path;

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn monorepo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        &root.join("pnpm-workspace.yaml"),
        "packages:\n  - packages/*\n",
    );
    write(&root.join(".gitignore"), "*.log\n");
    write(&root.join("packages/a/package.json"), "{}");
    write(&root.join("packages/a/src/index.ts"), "");
    write(&root.join("packages/b/package.json"), "{}");
    dir
}

#[test]
fn open_options_parse_strictly() {
    assert_eq!(OpenOptions::from_json("").unwrap(), OpenOptions::default());
    assert_eq!(
        OpenOptions::from_json("{}").unwrap(),
        OpenOptions::default()
    );
    let o = OpenOptions::from_json(
        r#"{"mode":"filesystem","symlinkMode":"nofollow","include":["**/*.md"],"eventBufferCapacity":16,"futureField":1}"#,
    )
    .unwrap();
    assert_eq!(o.mode.as_deref(), Some("filesystem"));
    assert_eq!(o.symlink_mode.as_deref(), Some("nofollow"));
    assert_eq!(o.include, Some(vec!["**/*.md".to_string()]));
    assert_eq!(o.event_buffer_capacity, Some(16));
    for bad in [
        "{invalid",
        r#"{"mode":1}"#,
        r#"{"include":"x"}"#,
        r#"{"eventBufferCapacity":-1}"#,
    ] {
        assert!(OpenOptions::from_json(bad).is_err(), "{bad}");
    }
}

#[test]
fn affected_scopes_are_always_node_ids() {
    let dir = monorepo();
    let ws = Workspace::open(dir.path(), OpenOptions::default()).unwrap();
    let snap = ws.current_snapshot();
    let scope_a = snap
        .planning
        .scopes
        .iter()
        .find(|s| s.package == "a")
        .unwrap()
        .clone();
    let file = dir.path().join("packages/a/src/index.ts");

    // Scope given as its root path resolves to the scope's node ID.
    let ev = DomainEvent::file(
        FileEventKind::FileModified,
        file.to_string_lossy(),
        None,
        Some(scope_a.root.clone()),
    );
    assert_eq!(affected_scopes(&snap, &ev), vec!["a".to_string()]);

    // Neither node nor scope: owner lookup.
    let ev = DomainEvent::file(
        FileEventKind::FileModified,
        file.to_string_lossy(),
        None,
        None,
    );
    assert_eq!(affected_scopes(&snap, &ev), vec!["a".to_string()]);

    // Workspace event without a node: every scope ID, no duplicates.
    let ev: DomainEvent =
        serde_json::from_str(r#"{"stream":"workspace","kind":"topologyChanged"}"#).unwrap();
    let all = affected_scopes(&snap, &ev);
    let mut expected: Vec<String> = snap
        .planning
        .scopes
        .iter()
        .map(|s| s.package.clone())
        .collect();
    expected.dedup();
    assert_eq!(all, expected);
    assert!(all
        .iter()
        .all(|id| !id.contains('/') || !Path::new(id).is_absolute()));
}

#[test]
fn explain_path_reports_rule_in_workspace_mode_and_filters_in_filesystem_mode() {
    let dir = monorepo();
    let ws = Workspace::open(dir.path(), OpenOptions::default()).unwrap();
    let log = dir.path().join("packages/a/debug.log");
    let r = ws.explain_path(&log);
    assert!(r.ignored);
    assert_eq!(r.ignore_rule.as_deref(), Some("*.log"));
    assert!(r.ignore_source.is_some());
    let src = ws.explain_path(&dir.path().join("packages/a/src/index.ts"));
    assert!(!src.ignored);
    assert_eq!(src.node.as_deref(), Some("a"));

    let fs_ws = Workspace::open(
        dir.path(),
        OpenOptions::from_json(r#"{"mode":"filesystem","include":["**/*.ts"]}"#).unwrap(),
    )
    .unwrap();
    assert!(
        !fs_ws
            .explain_path(&dir.path().join("packages/a/src/index.ts"))
            .ignored
    );
    assert!(
        fs_ws
            .explain_path(&dir.path().join("packages/a/package.json"))
            .ignored
    );
}

#[test]
fn rename_hints_use_camel_case_on_the_wire() {
    let mut ev = DomainEvent::file(FileEventKind::FileRenamed, "/r/b.ts", None, None);
    if let DomainEvent::File {
        from_path, to_path, ..
    } = &mut ev
    {
        *from_path = Some("/r/a.ts".into());
        *to_path = Some("/r/b.ts".into());
    }
    let json = serde_json::to_value(&ev).unwrap();
    assert_eq!(json["fromPath"], "/r/a.ts");
    assert_eq!(json["toPath"], "/r/b.ts");
    assert!(json.get("from_path").is_none());
}
