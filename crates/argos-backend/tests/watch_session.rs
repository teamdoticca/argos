//! m29 regression tests: shared watch session (ignore filtering, rebuild/recovery
//! classification, re-arm, root loss) driven by a scripted backend.

use argos_backend::{PlatformCapabilities, WatchBackend, WatchSession};
use argos_core::{
    DomainEvent, FileEventKind, OpenOptions, Result, SnapshotState, WatchScope, Workspace,
    WorkspaceEventKind, MAX_EVENT_BUFFER,
};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Script {
    batches: VecDeque<Vec<DomainEvent>>,
    starts: Vec<Vec<WatchScope>>,
    stops: usize,
}

struct ScriptedBackend(Arc<Mutex<Script>>);

impl WatchBackend for ScriptedBackend {
    fn name(&self) -> &str {
        "scripted"
    }
    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities {
            recursive_watch: true,
            rename_tracking: true,
            overflow_notifications: true,
            native_journaling: false,
            symlink_handling: false,
            max_watch_resources: None,
        }
    }
    fn start(&mut self, _workspace: &Workspace, scopes: &[WatchScope]) -> Result<()> {
        self.0.lock().unwrap().starts.push(scopes.to_vec());
        Ok(())
    }
    fn stop(&mut self) -> Result<()> {
        self.0.lock().unwrap().stops += 1;
        Ok(())
    }
    fn poll(&mut self) -> Result<Vec<DomainEvent>> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .batches
            .pop_front()
            .unwrap_or_default())
    }
    fn watched_roots(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

struct Harness {
    ws: Workspace,
    session: WatchSession,
    script: Arc<Mutex<Script>>,
}

impl Harness {
    fn open(root: &Path, options: OpenOptions) -> Self {
        let ws = Workspace::open(root, options).unwrap();
        let script = Arc::new(Mutex::new(Script::default()));
        let session = WatchSession::start(&ws, Box::new(ScriptedBackend(script.clone()))).unwrap();
        Self {
            ws,
            session,
            script,
        }
    }

    fn poll(&mut self, batch: Vec<DomainEvent>) -> Vec<DomainEvent> {
        self.script.lock().unwrap().batches.push_back(batch);
        self.session.poll(&self.ws).unwrap()
    }

    fn path(&self, rel: &str) -> String {
        format!(
            "{}/{rel}",
            self.ws.root().to_string_lossy().replace('\\', "/")
        )
    }

    fn file(&self, kind: FileEventKind, rel: &str) -> DomainEvent {
        DomainEvent::file(kind, self.path(rel), None, None)
    }

    fn rescan(&self, rel: &str, reason: &str) -> DomainEvent {
        DomainEvent::file_with_reason(FileEventKind::ScopeRescan, self.path(rel), reason)
    }

    fn topology(&self, rel: &str) -> DomainEvent {
        DomainEvent::Workspace {
            kind: WorkspaceEventKind::TopologyChanged,
            node: None,
            path: Some(self.path(rel)),
        }
    }

    fn snapshot_version(&self) -> u64 {
        self.ws.current_snapshot().identity.snapshot_version
    }

    fn starts(&self) -> usize {
        self.script.lock().unwrap().starts.len()
    }
}

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn monorepo(root: &Path) {
    write(
        &root.join("pnpm-workspace.yaml"),
        "packages:\n  - packages/*\n",
    );
    write(&root.join("package.json"), "{}");
    write(&root.join("packages/app/package.json"), "{}");
    write(&root.join("packages/app/src/index.ts"), "//");
    fs::create_dir_all(root.join("packages/app/node_modules/dep")).unwrap();
    fs::create_dir_all(root.join("packages/app/dist")).unwrap();
}

fn file_paths(events: &[DomainEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            DomainEvent::File { path, .. } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

fn has_rescan(events: &[DomainEvent], reason: &str) -> bool {
    events.iter().any(|e| {
        matches!(
            e,
            DomainEvent::File {
                kind: FileEventKind::ScopeRescan,
                reason: Some(r),
                ..
            } if r == reason
        )
    })
}

#[test]
fn workspace_mode_drops_ignored_events_and_enriches_owner() {
    let dir = tempfile::tempdir().unwrap();
    monorepo(dir.path());
    let mut h = Harness::open(dir.path(), OpenOptions::default());
    let before = h.snapshot_version();

    let batch = vec![
        h.file(
            FileEventKind::FileModified,
            "packages/app/node_modules/dep/index.js",
        ),
        h.file(FileEventKind::FileCreated, "packages/app/dist"),
        h.file(FileEventKind::FileModified, "packages/app/src/index.ts"),
        DomainEvent::file_renamed(
            h.path("packages/app/node_modules/dep/x.ts"),
            h.path("packages/app/src/x.ts"),
        ),
        DomainEvent::file_renamed(
            h.path("packages/app/dist/a.js"),
            h.path("packages/app/dist/b.js"),
        ),
        h.topology("packages/app/node_modules/dep/package.json"),
    ];
    let out = h.poll(batch);

    let paths = file_paths(&out);
    assert_eq!(
        paths,
        vec![
            h.path("packages/app/src/index.ts"),
            h.path("packages/app/src/x.ts")
        ],
        "got {out:?}"
    );
    assert!(out
        .iter()
        .all(|e| !matches!(e, DomainEvent::Workspace { .. })));
    assert_eq!(
        h.snapshot_version(),
        before,
        "ignored manifest must not rebuild"
    );
    match &out[0] {
        DomainEvent::File { node, scope, .. } => {
            assert_eq!(node.as_deref(), Some("app"));
            assert!(scope.is_some());
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn topology_changes_rebuild_once_and_rearm_with_new_scope() {
    let dir = tempfile::tempdir().unwrap();
    monorepo(dir.path());
    let mut h = Harness::open(dir.path(), OpenOptions::default());
    let before = h.snapshot_version();
    assert_eq!(h.starts(), 1);

    write(&dir.path().join("packages/web/package.json"), "{}");
    write(&dir.path().join("packages/web/src/main.ts"), "//");
    let batch = vec![
        h.topology("packages/web/package.json"),
        h.topology("pnpm-workspace.yaml"),
    ];
    let out = h.poll(batch);

    assert_eq!(h.snapshot_version(), before + 1, "one rebuild per poll");
    assert_eq!(h.starts(), 2, "backend re-armed after the plan changed");
    let rearmed = h.script.lock().unwrap().starts[1].clone();
    assert!(
        rearmed.iter().any(|s| s.package == "web"),
        "got {rearmed:?}"
    );
    assert!(out.iter().any(|e| matches!(
        e,
        DomainEvent::File {
            kind: FileEventKind::ScopeRescan,
            node: Some(n),
            reason: Some(r),
            ..
        } if n == "web" && r == "scope-added"
    )));
    assert!(out.iter().any(|e| matches!(
        e,
        DomainEvent::Workspace {
            kind: WorkspaceEventKind::TopologyChanged,
            ..
        }
    )));
}

#[test]
fn unchanged_plan_after_rebuild_does_not_rearm() {
    let dir = tempfile::tempdir().unwrap();
    monorepo(dir.path());
    let mut h = Harness::open(dir.path(), OpenOptions::default());
    let batch = vec![h.topology("packages/app/package.json")];
    let out = h.poll(batch);
    assert_eq!(h.starts(), 1);
    assert!(!has_rescan(&out, "scope-added"));
}

#[test]
fn ignore_file_edit_rebuilds_and_filters_following_events() {
    let dir = tempfile::tempdir().unwrap();
    monorepo(dir.path());
    write(&dir.path().join("packages/app/generated/a.ts"), "//");
    let mut h = Harness::open(dir.path(), OpenOptions::default());
    let content_before = h.ws.current_snapshot().identity.content_version;

    write(&dir.path().join(".gitignore"), "generated/\n");
    let batch = vec![h.file(FileEventKind::FileModified, ".gitignore")];
    h.poll(batch);
    assert_eq!(
        h.ws.current_snapshot().identity.content_version,
        content_before + 1
    );

    let batch = vec![h.file(FileEventKind::FileModified, "packages/app/generated/a.ts")];
    let out = h.poll(batch);
    assert!(out.is_empty(), "got {out:?}");
}

#[test]
fn uncertain_rename_and_platform_hints_do_not_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    monorepo(dir.path());
    let mut h = Harness::open(dir.path(), OpenOptions::default());
    let before = h.snapshot_version();
    let batch = vec![
        h.rescan("packages/app/src/index.ts", "uncertain-rename"),
        h.rescan("packages/app/src", "platform-other"),
    ];
    let out = h.poll(batch);
    assert_eq!(h.snapshot_version(), before);
    assert_eq!(h.ws.current_snapshot().identity.state, SnapshotState::Ready);
    assert!(has_rescan(&out, "uncertain-rename"));
    assert!(has_rescan(&out, "platform-other"));
}

#[test]
fn overflow_recovers_without_rearm() {
    let dir = tempfile::tempdir().unwrap();
    monorepo(dir.path());
    let mut h = Harness::open(dir.path(), OpenOptions::default());
    let before = h.snapshot_version();
    let batch = vec![h.rescan("", "overflow"), h.rescan("", "overflow")];
    let out = h.poll(batch);
    assert_eq!(h.snapshot_version(), before + 2, "recovering + rebuilt");
    assert_eq!(h.ws.current_snapshot().identity.state, SnapshotState::Ready);
    assert_eq!(h.starts(), 1);
    assert!(has_rescan(&out, "overflow"));
}

#[test]
fn watch_failed_recovers_and_rearms() {
    let dir = tempfile::tempdir().unwrap();
    monorepo(dir.path());
    let mut h = Harness::open(dir.path(), OpenOptions::default());
    let batch = vec![DomainEvent::file_with_reason(
        FileEventKind::ScopeRescan,
        String::new(),
        "watch-failed",
    )];
    let out = h.poll(batch);
    assert_eq!(h.starts(), 2);
    assert_eq!(h.script.lock().unwrap().stops, 1);
    assert!(has_rescan(&out, "watch-failed"));
}

#[test]
fn missing_root_degrades_once_then_restores_and_rearms() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    monorepo(&root);
    let mut h = Harness::open(&root, OpenOptions::default());

    fs::remove_dir_all(&root).unwrap();
    let first = h.poll(Vec::new());
    assert_eq!(
        h.ws.current_snapshot().identity.state,
        SnapshotState::Degraded
    );
    assert!(has_rescan(&first, "root-unavailable"), "got {first:?}");
    let degraded_version = h.snapshot_version();

    for _ in 0..3 {
        let batch = vec![h.rescan("", "root-unavailable")];
        let out = h.poll(batch);
        assert!(out.is_empty(), "no repeated events while missing: {out:?}");
        assert_eq!(h.snapshot_version(), degraded_version, "no version churn");
    }

    monorepo(&root);
    let restored = h.poll(Vec::new());
    assert_eq!(h.ws.current_snapshot().identity.state, SnapshotState::Ready);
    assert!(has_rescan(&restored, "root-restored"), "got {restored:?}");
    assert_eq!(h.starts(), 2, "backend re-armed when the root returned");
}

#[test]
fn filesystem_mode_keeps_include_filters_and_directory_events() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("Album")).unwrap();
    fs::create_dir_all(dir.path().join("node_modules")).unwrap();
    let mut h = Harness::open(
        dir.path(),
        OpenOptions {
            mode: Some("filesystem".into()),
            include: Some(vec!["**/*.flac".into()]),
            ..Default::default()
        },
    );
    let batch = vec![
        h.file(FileEventKind::FileCreated, "Album"),
        h.file(FileEventKind::FileCreated, "Album/a.flac"),
        h.file(FileEventKind::FileCreated, "Album/cover.txt"),
        h.file(FileEventKind::FileCreated, "node_modules/b.flac"),
    ];
    let out = h.poll(batch);
    assert_eq!(
        file_paths(&out),
        vec![
            h.path("Album"),
            h.path("Album/a.flac"),
            h.path("node_modules/b.flac")
        ]
    );
}

#[test]
fn event_buffer_capacity_is_clamped() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::open(
        dir.path(),
        OpenOptions {
            mode: Some("filesystem".into()),
            event_buffer_capacity: Some(usize::MAX),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(ws.event_buffer_capacity(), MAX_EVENT_BUFFER);
}
