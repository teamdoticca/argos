# m30 — Discovery robustness

**Status:** in_progress

## Goal

Make topology discovery correct and resilient on real monorepos. Today two packages with the same directory name (`apps/web`, `packages/web`) get the same node ID, one malformed manifest fails `Open` outright, workspace globs only understand `dir/*` and exact paths, eight providers each walk the whole tree, watch hints only know five topology manifests, and the macOS case probe writes files into the opened root.

Part of the **0.2.0** release line (m28–m31). Node ID changes are breaking and get migration notes.

## Acceptance criteria

- [x] Node IDs are unique per snapshot: an ID stays the directory/file name when unique; colliding IDs become root-relative paths (`apps/web`, `packages/web`); outside-root nodes use their display path
- [x] A malformed or unreadable manifest (`package.json`, `pnpm-workspace.yaml`, `Cargo.toml`, `.gitmodules`, `.workspace`, `*.sln`) no longer fails `Open`/rebuild: the provider is skipped, other providers still run, the snapshot is `degraded` and `planning.coverage.notes` carries `manifest-error:<file>: <reason>`
- [x] npm/yarn/pnpm workspace globs support `*`, `**`, nested segments and `!` negations; glob-expanded directories count only when they contain a package manifest (`package.json`, `package.yaml`, `package.json5`)
- [x] One shared tree walk feeds every walking provider instead of one walk per provider
- [x] One topology-manifest definition in `argos-core` is used by watch hints; a manifest change emits `topologyChanged` and keeps its file event
- [x] The case-sensitivity probe never writes into the opened root and reports the volume correctly
- [x] Regression tests for every item; `cargo fmt`, `clippy -D warnings` and `cargo test --workspace` green on Windows and Linux
- [x] CHANGELOG 0.2.0 entries with migration notes; COMPATIBILITY updated
- [ ] PR CI on Windows/Linux/macOS (macOS verifies the case probe)

## Non-goals

- Typed contract, binding API parity, async Node APIs (m31)
- Reading package names from manifests as IDs
- Changing `schemaVersion`
