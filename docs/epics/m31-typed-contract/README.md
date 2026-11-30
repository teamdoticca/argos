# m31 — Typed contract and binding parity

**Status:** in_progress

## Goal

Give the snapshot contract a machine-readable definition and make both bindings expose the same, typed surface. Today the C# wrapper returns raw JSON strings and TypeScript returns `any`; the two bindings expose different operations (`explainScope`, `platformInfo`, `validate` are missing in places); `explainPath` and `getAffectedScopes` are implemented twice with different results; C# frees the native handle while `WatchAsync` may still use it; `OpenAsync` is synchronous; Node `open`, `rebuild` and `poll` block the event loop; malformed FFI options JSON is silently ignored.

Last epic of the **0.2.0** release line (m28–m31). Binding API changes are breaking and get migration notes.

## Acceptance criteria

- [x] One core implementation for open-options parsing, mode-aware `explainPath` (with rule and source) and `getAffectedScopes`; FFI and napi call it
- [x] Malformed or mistyped open-options JSON fails `Open` in both bindings
- [x] `getAffectedScopes` always returns scope node IDs (never a scope root path)
- [x] JSON Schema for the public contract generated from the Rust types and checked in; TypeScript declarations generated from the same types; a test fails when either is stale
- [x] Binding parity: `explainScope`, `platformInfo` and snapshot validation in both bindings
- [x] C#: typed records for every result and event, `SafeHandle`-owned native handle (dispose during watch is safe), `OpenAsync` runs off the caller thread
- [x] Node: typed `index.d.ts`, async `openAsync` / `rebuildSnapshotAsync` / `watchPollAsync`, `watch()` no longer blocks the event loop, panics become JS errors
- [x] Regression tests; `cargo fmt`, `clippy -D warnings`, `cargo test --workspace` green on Windows and Linux; npm and NuGet smokes green
- [x] CHANGELOG 0.2.0 entries with migration notes; binding READMEs and COMPATIBILITY updated
- [ ] PR CI on Windows/Linux/macOS

## Non-goals

- Push-based Node events through thread-safe functions (async polling only)
- Generated C# code (records are hand-written and checked against real snapshots)
- Changing `schemaVersion` or the JSON shape of the snapshot
