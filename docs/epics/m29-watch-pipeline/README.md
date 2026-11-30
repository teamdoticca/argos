# m29 — Watch pipeline

**Status:** in_progress

## Goal

Make workspace-mode watching trustworthy and keep it aligned with the current snapshot. Today watch events in workspace mode bypass the ignore engine (a `node_modules` install under a flat package root floods consumers and triggers rebuilds for every nested `package.json`), every `scopeRescan` hint (including uncertain renames) forces a full recovery rebuild, watchers are never re-armed after the scope plan changes or the root returns, and the poll pipeline is duplicated between the C ABI and the Node binding.

## Acceptance criteria

- [x] One shared watch session in `argos-backend` owns poll → classify → rebuild/recover → re-arm → filter → enrich; the C ABI and the Node binding both use it
- [x] Workspace-mode file events, directory events, renames and topology hints are dropped when the ignore engine ignores the path (renames pass when either side is eligible)
- [x] Topology manifests and ignore files (`.gitignore`, `.ignore`, `.cursorignore`) trigger at most one rebuild per poll; ignored manifests never do
- [x] Only `overflow`, `watch-failed` and `root-unavailable` trigger recovery; `uncertain-rename` and `platform-other` hints pass through without a rebuild
- [x] After a rebuild whose watch roots changed, or after `watch-failed`, the backend is re-armed with the new plan; newly planned scopes receive a `scopeRescan` with reason `scope-added`
- [x] A missing root marks the snapshot `degraded` once (no version churn while it stays missing); when the root returns the session recovers, re-arms and emits `scopeRescan` with reason `root-restored`
- [x] `eventBufferCapacity` is clamped to a documented maximum
- [x] C ABI entry points catch panics and report them as errors; handles are borrowed immutably
- [x] Deterministic regression tests (scripted backend) for every item above; `cargo fmt`, `clippy -D warnings` and `cargo test --workspace` green
- [x] Changelog and compatibility notes updated in English
- [x] Release target chosen by the owner: ships with m28 in **0.1.12**
- [ ] PR CI on Windows/Linux/macOS; owner-authorized publish and tag `v0.1.12`

## Non-goals

- Node ID uniqueness, discovery performance, the full polyglot topology-manifest list and malformed-manifest degradation (m30)
- Typed contract, binding API parity, `SafeHandle`, async Node APIs (m31)
- Time-based debouncing across polls; consumers own durable queues and reconciliation
- Changing `schemaVersion` or the `DomainEvent` shape
