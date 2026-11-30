//! Shared watch session: poll → classify → rebuild/recover → re-arm → filter → enrich.
//!
//! Bindings (C ABI, Node) construct the native backend and serialize results; everything
//! between the raw backend batch and the consumer-visible events lives here.

use crate::{collect_watch_roots, WatchBackend};
use argos_core::{
    find_owner, DiscoveryMode, DomainEvent, FileEventKind, Result, SnapshotState, WatchScope,
    Workspace, WorkspaceEventKind, WorkspaceSnapshot,
};
use notify::RecursiveMode;
use std::path::Path;

/// Ignore files whose edits change the ignore engine (and therefore the scope plan).
const IGNORE_FILES: &[&str] = &[".gitignore", ".ignore", ".cursorignore"];

pub const REASON_OVERFLOW: &str = "overflow";
pub const REASON_WATCH_FAILED: &str = "watch-failed";
pub const REASON_ROOT_UNAVAILABLE: &str = "root-unavailable";
pub const REASON_ROOT_RESTORED: &str = "root-restored";
pub const REASON_SCOPE_ADDED: &str = "scope-added";

/// One active watch over a workspace, armed with the scope plan of a snapshot.
pub struct WatchSession {
    backend: Box<dyn WatchBackend>,
    scopes: Vec<WatchScope>,
    root_lost: bool,
}

#[derive(Default)]
struct Classified {
    events: Vec<DomainEvent>,
    recover: bool,
    rearm: bool,
    rebuild: bool,
}

impl WatchSession {
    /// Arm `backend` with the current snapshot's scope plan.
    pub fn start(workspace: &Workspace, mut backend: Box<dyn WatchBackend>) -> Result<Self> {
        let scopes = workspace.current_snapshot().planning.scopes.clone();
        backend.start(workspace, &scopes)?;
        Ok(Self {
            backend,
            scopes,
            root_lost: false,
        })
    }

    pub fn stop(&mut self) -> Result<()> {
        self.backend.stop()
    }

    pub fn backend(&self) -> &dyn WatchBackend {
        self.backend.as_ref()
    }

    pub fn backend_mut(&mut self) -> &mut dyn WatchBackend {
        self.backend.as_mut()
    }

    /// Drain the backend and return consumer-visible events for the current snapshot.
    pub fn poll(&mut self, workspace: &Workspace) -> Result<Vec<DomainEvent>> {
        let root = workspace.root();
        if !root.exists() {
            // Discard whatever the backend still holds; report the loss once.
            let _ = self.backend.poll();
            if self.root_lost {
                return Ok(Vec::new());
            }
            self.root_lost = true;
            if workspace.current_snapshot().identity.state != SnapshotState::Degraded {
                workspace.mark_degraded_root_unavailable(REASON_ROOT_UNAVAILABLE)?;
            }
            return Ok(vec![root_rescan(root, REASON_ROOT_UNAVAILABLE)]);
        }

        if self.root_lost {
            self.root_lost = false;
            let _ = self.backend.poll();
            let mut out = Vec::new();
            if self.recover(workspace)? {
                out.push(root_rescan(root, REASON_ROOT_RESTORED));
                out.extend(self.rearm(workspace, true)?);
            } else {
                self.root_lost = !root.exists();
                out.push(root_rescan(root, REASON_ROOT_UNAVAILABLE));
            }
            return Ok(enrich_all(&workspace.current_snapshot(), out));
        }

        let raw = self.backend.poll()?;
        let classified = classify(workspace, raw);
        let mut out = classified.events;

        let rebuilt = if classified.recover {
            self.recover(workspace)?
        } else if classified.rebuild {
            workspace.rebuild_snapshot().is_ok()
        } else {
            false
        };
        if rebuilt || classified.rearm {
            out.extend(self.rearm(workspace, classified.rearm)?);
        }
        Ok(enrich_all(&workspace.current_snapshot(), out))
    }

    /// `recovering` → rebuilt snapshot; `degraded` when the rebuild fails.
    fn recover(&mut self, workspace: &Workspace) -> Result<bool> {
        workspace.mark_recovering()?;
        match workspace.rebuild_snapshot() {
            Ok(_) => Ok(true),
            Err(e) => {
                workspace
                    .mark_degraded_root_unavailable(&format!("{REASON_ROOT_UNAVAILABLE}:{e}"))?;
                Ok(false)
            }
        }
    }

    /// Re-arm the backend when the plan's watch roots changed (or when forced) and
    /// return `scopeRescan(scope-added)` hints for newly planned scopes.
    fn rearm(&mut self, workspace: &Workspace, force: bool) -> Result<Vec<DomainEvent>> {
        let next = workspace.current_snapshot().planning.scopes.clone();
        if !force && watch_root_key(&next) == watch_root_key(&self.scopes) {
            self.scopes = next;
            return Ok(Vec::new());
        }
        let added = next
            .iter()
            .filter(|s| !self.scopes.iter().any(|o| o.root == s.root))
            .map(|s| DomainEvent::File {
                kind: FileEventKind::ScopeRescan,
                path: s.root.clone(),
                node: Some(s.package.clone()),
                scope: Some(s.root.clone()),
                from_path: None,
                to_path: None,
                reason: Some(REASON_SCOPE_ADDED.into()),
            })
            .collect();
        let _ = self.backend.stop();
        self.backend.start(workspace, &next)?;
        self.scopes = next;
        Ok(added)
    }
}

fn classify(workspace: &Workspace, raw: Vec<DomainEvent>) -> Classified {
    let mut c = Classified::default();
    for ev in raw {
        match &ev {
            DomainEvent::File {
                kind: FileEventKind::ScopeRescan,
                reason,
                ..
            } => {
                match reason.as_deref() {
                    Some(REASON_OVERFLOW) => c.recover = true,
                    Some(r)
                        if r == REASON_WATCH_FAILED || r.starts_with(REASON_ROOT_UNAVAILABLE) =>
                    {
                        // The root exists again (checked by the caller): watches may be gone.
                        c.recover = true;
                        c.rearm = true;
                    }
                    // uncertain-rename, platform-other, …: hints only.
                    _ => {}
                }
                c.events.push(ev);
            }
            DomainEvent::Workspace {
                kind: WorkspaceEventKind::TopologyChanged,
                path,
                ..
            } => {
                let eligible = path
                    .as_deref()
                    .map(|p| workspace.file_event_eligible(Path::new(p)))
                    .unwrap_or(true);
                if eligible {
                    c.rebuild = true;
                    c.events.push(ev);
                }
            }
            DomainEvent::File { .. } => {
                if file_event_eligible(workspace, &ev) {
                    if workspace.mode() == DiscoveryMode::Workspace && touches_ignore_file(&ev) {
                        c.rebuild = true;
                    }
                    c.events.push(ev);
                }
            }
            DomainEvent::Workspace { .. } => c.events.push(ev),
        }
    }
    c
}

fn file_event_eligible(ws: &Workspace, event: &DomainEvent) -> bool {
    let DomainEvent::File {
        kind,
        path,
        from_path,
        to_path,
        ..
    } = event
    else {
        return true;
    };
    let eligible = |p: &str| ws.file_event_eligible(Path::new(p));
    match kind {
        FileEventKind::ScopeRescan => true,
        FileEventKind::FileRenamed => {
            let from_ok = from_path.as_deref().map(eligible).unwrap_or(false);
            let to_ok = eligible(to_path.as_deref().unwrap_or(path));
            from_ok || to_ok
        }
        _ => {
            if ws.mode() == DiscoveryMode::Filesystem && Path::new(path).is_dir() {
                return true;
            }
            eligible(path)
        }
    }
}

fn touches_ignore_file(event: &DomainEvent) -> bool {
    let DomainEvent::File {
        path,
        from_path,
        to_path,
        ..
    } = event
    else {
        return false;
    };
    [Some(path), from_path.as_ref(), to_path.as_ref()]
        .into_iter()
        .flatten()
        .any(|p| {
            Path::new(p)
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| IGNORE_FILES.contains(&n))
        })
}

fn watch_root_key(scopes: &[WatchScope]) -> Vec<(String, bool)> {
    let mut key: Vec<(String, bool)> = collect_watch_roots(scopes)
        .into_iter()
        .map(|(p, m)| {
            (
                p.to_string_lossy().replace('\\', "/"),
                matches!(m, RecursiveMode::Recursive),
            )
        })
        .collect();
    key.sort();
    key.dedup();
    key
}

fn root_rescan(root: &Path, reason: &str) -> DomainEvent {
    DomainEvent::file_with_reason(
        FileEventKind::ScopeRescan,
        root.to_string_lossy().replace('\\', "/"),
        reason,
    )
}

fn enrich_all(snapshot: &WorkspaceSnapshot, events: Vec<DomainEvent>) -> Vec<DomainEvent> {
    events
        .into_iter()
        .map(|ev| enrich_event(snapshot, ev))
        .collect()
}

/// Fill `node` / `scope` from the snapshot owner when the backend did not set them.
pub fn enrich_event(snapshot: &WorkspaceSnapshot, event: DomainEvent) -> DomainEvent {
    match event {
        DomainEvent::File {
            kind,
            path,
            node,
            scope,
            from_path,
            to_path,
            reason,
        } => {
            let owner = if node.is_none() || scope.is_none() {
                find_owner(snapshot, Path::new(&path))
            } else {
                None
            };
            let node = node.or_else(|| owner.as_ref().map(|o| o.node_id.clone()));
            let scope = scope.or_else(|| {
                owner.as_ref().and_then(|o| {
                    snapshot
                        .planning
                        .scopes
                        .iter()
                        .find(|s| s.package == o.node_id)
                        .map(|s| s.root.clone())
                })
            });
            DomainEvent::File {
                kind,
                path,
                node,
                scope,
                from_path,
                to_path,
                reason,
            }
        }
        other => other,
    }
}
