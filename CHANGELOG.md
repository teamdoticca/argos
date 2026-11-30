# Changelog

## Unreleased

## 0.2.0 (in preparation)

Collects the m28–m31 work in one minor release. 0.1.12 was prepared but never published; the next public version is 0.2.0. Breaking changes are listed under migration notes.

- Evaluate ignore rules relative to the workspace root: an ancestor directory named like a hard default (`build`, `dist`, `target`, `vendor`, `.cache`, …) no longer marks the whole workspace as ignored or drops source scopes.
- Use real gitignore semantics for `.gitignore`, `.ignore` and `.cursorignore` (anchoring, negation, directory-only patterns, ignored-directory contents); nested `.gitignore` files apply relative to their own directory and the nested scan skips hard-default directories.
- Fold case for hard defaults, ignore files and filesystem-mode include/exclude globs on case-insensitive volumes (for example `Pods`, `*.LOG`, `**/*.FLAC`).
- Reload ignore rules on `rebuild_snapshot`; changed rules bump `contentVersion`.
- `explainPath.ignoreRule` reports the original ignore line or hard-default pattern; `planning.ignores` keeps its descriptive format and `schemaVersion` stays 1.
- `find_owner` respects path-component boundaries (`packages/app` no longer owns `packages/app-admin`) and reuses stored node identities.
- Canonicalize missing paths through their deepest existing ancestor so deleted-file events resolve under Windows short names and macOS `/var` symlinks.
- Share one watch session between the C ABI and the Node binding (poll, classify, rebuild/recover, re-arm, filter, enrich).
- Filter workspace-mode watch events through the ignore engine: `node_modules`, `dist`, `.git`, gitignored paths and their `package.json` files no longer reach consumers or trigger rebuilds.
- Rebuild at most once per poll on topology-manifest or ignore-file changes; re-arm the watcher when the scope plan's watch roots change and emit `scopeRescan` (`scope-added`) for new scopes.
- Recover only on `overflow`, `watch-failed` and `root-unavailable`; `uncertain-rename` and `platform-other` hints no longer bump `snapshotVersion`.
- Mark a missing root `degraded` once without version churn; recover, re-arm and emit `scopeRescan` (`root-restored`) when it returns.
- Clamp `eventBufferCapacity` to 262144; catch panics at the C ABI boundary and borrow handles immutably.
- Give colliding node IDs their root-relative path (`apps/web`, `packages/web`); unique IDs are unchanged.
- Keep `Open` and rebuild working when a manifest is malformed or unreadable: the provider is skipped, the snapshot is `degraded`, and `planning.coverage.notes` carries `manifest-error:<file>: <reason>`.
- Support `**`, nested segments and `!` negations in npm/yarn/pnpm workspace globs; glob-matched directories need a package manifest (`package.json`, `package.yaml`, `package.json5`).
- Walk the workspace tree once for all walking providers.
- Use one topology-manifest definition (`is_topology_manifest`) for watch hints, covering every provider; manifest changes emit `topologyChanged` and keep their file event. Linux and macOS backends now also watch root manifests and ignore files, like Windows.
- Detect case sensitivity without writing probe files into the opened root.
- Publish the contract as JSON Schema (`contract/argos.schema.json`) and TypeScript declarations (`types.d.ts` in the npm package), both generated from the Rust types; CI fails when either is stale.
- Serialize file-event rename hints as `fromPath` / `toPath`, as documented (they were emitted as `from_path` / `to_path`).
- Share open-options parsing, `explainPath` and `getAffectedScopes` between the C ABI and the Node binding; filesystem-mode `explainPath` applies include/exclude filters and workspace-mode `explainPath` reports `ignoreRule` / `ignoreSource` in both.
- Reject malformed or mistyped open-options JSON in both bindings (the C ABI ignored it).
- Node: typed `index.d.ts`; `Workspace.open` accepts an options object or JSON text; new `openAsync`, `rebuildSnapshotAsync`, `watchPollAsync`, `explainScope`, `platformInfo` and `validateSnapshot`; `watch()` polls off the event loop; panics become JS errors.
- .NET: typed records for snapshots, events and diagnostics (`ArgosJson.Options` for custom serialization); new `ExplainScope`, `PlatformInfo`, `ValidateSnapshot` and `RebuildSnapshotAsync`; the native handle is a `SafeHandle`, so disposing during `WatchAsync` or another call is memory-safe; `OpenAsync` runs on the thread pool.

### Migration notes

- **Node IDs:** nodes whose directory or file name collides with another node now use their root-relative path as `id` (and as `planning.scopes[].package`, owner and event `node`). Re-key any stored IDs for such packages; unique IDs are unchanged.
- **Workspace globs:** `packages/*` (and other globs) no longer turn folders without a package manifest into nodes. Exact paths in workspace lists are unchanged.
- **Manifest events:** a topology-manifest change now yields both `topologyChanged` and the file event (previously only `topologyChanged`).
- **Malformed manifests:** `Open` no longer throws for a broken root manifest; check `identity.state == "degraded"` and `planning.coverage.notes` for `manifest-error:` entries.
- **Rename hints:** read `fromPath` / `toPath` instead of `from_path` / `to_path` on file events.
- **`getAffectedScopes`:** always returns scope node IDs. A file event whose `scope` was set used to return that scope's root path.
- **Open options:** invalid options JSON (or a field of the wrong type) now fails `Open` in the C ABI and .NET instead of being ignored.
- **.NET API:** members return typed records instead of JSON strings: `CurrentSnapshot` → `WorkspaceSnapshot` (raw JSON: `CurrentSnapshotJson`), `RebuildSnapshot()` → `WorkspaceSnapshot` (raw: `RebuildSnapshotJson()`), `ExplainPath` → `ExplainPathResult`, `FindOwner` → `OwnerHit?`, `ListScopes` → `IReadOnlyList<WatchScope>`, `ListNodes` → `IReadOnlyList<WorkspaceNode>`, `Health` → `HealthReport`, `ComputeDelta` → `SnapshotDelta`, `WatchAsync` → `IAsyncEnumerable<DomainEvent>` (`FileEvent` / `WorkspaceEvent`). `GetAffectedScopes` accepts a `DomainEvent` or JSON text. Calls after `Dispose` throw `ObjectDisposedException`; disposing during `WatchAsync` ends the enumeration with `ObjectDisposedException`.
- **Node API:** runtime shapes are unchanged; TypeScript users get concrete types instead of `any` / `object`, which can surface new compile errors. `watch()` yields `DomainEvent` values and awaits `watchPollAsync()`.

## 0.1.11

- Ignore non-mutating filesystem access notifications (open, read, close-after-read) before the bounded watch queue so read-only scans cannot fake `fileModified` or overflow into `scopeRescan`.
- Preserve close-after-write (`Access(Close(Write))` / ambiguous `Close(Any)`) as `fileModified`; keep create/modify/delete/rename/topology and genuine overflow recovery.
- Add Linux access-noise integration tests and Bookworm Node `followConfined` idle-scan validation via `scripts/validate-access-noise-bookworm.sh`.

## 0.1.10

- Add opt-in filesystem-only open mode (`mode: "filesystem"`) for explicitly registered directory roots.
- Add consumer include/exclude path filters, coverage diagnostics and symlink policies (`nofollow`, `followConfined`, `follow`).
- Surface rename hints (`fromPath`/`toPath`) and recovery reasons on file events; bound watch event buffering with overflow → `scopeRescan`.
- Preserve workspace-mode defaults and topology discovery when filesystem mode is not selected.
- Document Debian Bookworm + Node 24 packaged-addon validation via `scripts/validate-filesystem-bookworm.sh` (Bookworm-built native).
- Replace deprecated `serde_yaml` with maintained `serde_norway` to clear `RUSTSEC-2024-0449` (`unsafe-libyaml` unmaintained).

## 0.1.9

- Add managed NuGet targets for .NET 8, .NET 9, and .NET 10.
- Add a stable public strong-name identity to the managed Argos wrapper.
- Expand RID consumer smoke coverage across all supported .NET target frameworks.

## 0.1.8

- Add MIT license text to source, npm and NuGet distribution.
- Add contribution, security, support, compatibility and release guidance.
- Add pinned toolchain verification, strict cross-platform Rust checks and publication safeguards.
- Document C ABI ownership and synchronization requirements.
- Normalize Rust formatting and conditional backend imports without changing snapshot semantics.
- Upgrade notify to 8.2, removing the unmaintained instant dependency.
- Use locked native builds and shared MSVC toolchain selection; make watch-smoke cleanup safe on timeout.
- Migrate to toml 1.1 document parsing and coordinated napi 3 bindings/CLI, preserving the public Node API and locked native builds.
- Update uuid and napi-build patches, group coupled Cargo napi upgrades, and expand Node API compatibility smoke checks.

## 0.1.7

- Discover PHP, Python, Go, Gradle, Maven and operational manifests.
- Share skip-directory and ignore defaults for generated dependency trees.

## 0.1.6

- Watch package-root sources in flat projects, not only their manifests.

## 0.1.5

- Assemble NuGet native assets for win-x64, linux-x64, linux-arm64, osx-arm64 and osx-x64.

## 0.1.4

- Discover document roots and guidance paths.
- Publish the NuGet package publicly using Trusted Publishing.

## Earlier Releases

See [completed epics](docs/roadmap.md) for historical engineering notes. The entries above summarize recorded milestones; they do not imply independently verified GitHub release dates.
