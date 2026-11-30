# m29 design — Watch pipeline

## Problems

1. `Workspace::file_event_eligible` returns `true` in workspace mode, so the ignore engine never filters watch events. Flat package roots (`watch: ["."]`) watch `node_modules`, `dist`, `.git` recursively.
2. `map_notify_event` turns every file named like a topology manifest into `TopologyChanged` before any filter runs, so `node_modules/*/package.json` writes trigger full rebuilds.
3. Both bindings treat any `scopeRescan` as overflow and run `mark_recovering` + rebuild (two snapshot versions), including `uncertain-rename` and `platform-other` hints.
4. The backend keeps the watch roots from `watch_start`. Scopes added by a rebuild are never watched; roots lost to `watch-failed` or a deleted root are never restored.
5. While the root is missing, every poll re-marks the snapshot (`recovering` → `degraded`), bumping `snapshotVersion` forever.
6. The poll pipeline is copied in `argos-ffi` and `argos-napi`.
7. `eventBufferCapacity` is unbounded (`sync_channel` preallocates); C ABI entry points may unwind across `extern "C"`; `as_handle` hands out `&mut` to a shared handle.

## Shared session

`argos_backend::WatchSession` wraps a `Box<dyn WatchBackend>` plus the scope plan it was armed with:

```text
poll(workspace):
  raw = backend.poll()
  classify:
    recovery   = scopeRescan with reason overflow | watch-failed | root-unavailable
    rebuild    = non-ignored TopologyChanged, or non-ignored ignore-file event
  root missing  → degrade once (only on transition), emit root-unavailable once, stop
  root restored (snapshot degraded by root-unavailable, root exists)
                → recover + re-arm, emit scopeRescan(root-restored)
  recovery      → mark_recovering + rebuild (degraded on failure), re-arm on watch-failed
  rebuild       → rebuild_snapshot (once per poll)
  after rebuild → if watch roots changed: stop + start backend with the new plan,
                  emit scopeRescan(scope-added) for each new scope root
  filter        → Workspace::file_event_eligible (ignore engine in workspace mode,
                  include/exclude filters in filesystem mode)
  enrich        → find_owner node + scope
```

Bindings keep only backend construction (`create_native_backend`, which cannot live in `argos-backend` because the OS crates depend on it) and serialization.

## Eligibility

`Workspace::file_event_eligible` in workspace mode returns `!ignore.is_ignored(path)` for files and directories. Filesystem mode keeps the m26 behavior (directories pass, files use include/exclude). Renames pass when either side is eligible. `TopologyChanged` with a path follows the same rule; without a path it always passes.

## Recovery reasons

| Reason | Action |
|--------|--------|
| `overflow` | recover (rebuild) |
| `watch-failed` | recover + re-arm |
| `root-unavailable` | degrade once; recover + re-arm when the root returns |
| `uncertain-rename`, `platform-other` | pass through, no rebuild |

## Limits and safety

- `MAX_EVENT_BUFFER = 262_144`; `OpenOptions.event_buffer_capacity` is clamped to `1..=MAX_EVENT_BUFFER`.
- Every C ABI entry point runs inside `catch_unwind`; a panic returns `-1` with `last_error` set to `panic: …`.
- `as_handle` returns `&WorkspaceHandle`; all mutation goes through `Workspace` interior locks and the watch `Mutex`.

## Contract

No `schemaVersion` or `DomainEvent` shape change. New `scopeRescan` reasons: `scope-added`, `root-restored`. Fewer events reach consumers in workspace mode (ignored paths), and uncertain-rename hints no longer bump `snapshotVersion`.
