# m31 design

## Shared core operations

`argos-core` gains:

- `OpenOptions::from_json(&str)`: serde deserialization (camelCase). Empty input or `{}` gives defaults; invalid JSON or wrong field types return `ArgosError::Parse`. Unknown fields are ignored.
- `Workspace::explain_path(&Path) -> ExplainPathResult`: workspace mode uses the ignore engine (rule and source); filesystem mode uses the path filter.
- `affected_scopes(&WorkspaceSnapshot, &DomainEvent) -> Vec<String>`: a file event resolves to one node ID (event `node`, then the scope whose root equals event `scope`, then the path owner); a workspace event without a node returns every scope node ID. The result never contains paths.

FFI and napi drop their local copies.

## Contract generation

A `contract` feature on `argos-core` derives `schemars::JsonSchema` and `ts_rs::TS` on every public contract type. The unpublished `argos-contract` crate renders:

- `contract/argos.schema.json`: JSON Schema with `WorkspaceSnapshot`, `DomainEvent`, `SnapshotDelta`, diagnostics results and `OpenOptions` under `$defs`.
- `bindings/npm/types.d.ts`: TypeScript declarations from the same types.

`cargo test --workspace` compares both files with fresh output; `ARGOS_UPDATE_CONTRACT=1` rewrites them. 64-bit counters are declared as `number` in TypeScript (JSON numbers).

## C#

- `WorkspaceSafeHandle : SafeHandle` owns the native pointer; every P/Invoke takes the safe handle, so `Dispose` during a call defers the free until the call returns, and later calls throw `ObjectDisposedException`.
- Records in `Contract.cs` mirror the schema; `ArgosJson.Options` uses web defaults and camelCase string enums; `DomainEvent` is polymorphic on `stream`.
- Typed members by default (`CurrentSnapshot`, `RebuildSnapshot`, `ExplainPath`, `ExplainScope`, `FindOwner`, `ListNodes`, `ListScopes`, `Health`, `PlatformInfo`, `ValidateSnapshot`, `ComputeDelta`, `GetAffectedScopes`, `WatchAsync`); `CurrentSnapshotJson` / `RebuildSnapshotJson` keep raw access.
- `OpenAsync` runs `Open` on the thread pool.

## Node

- The native class holds `Arc<Workspace>` and `Arc<Mutex<Option<WatchSession>>>`; `AsyncTask`s back `openAsync`, `rebuildSnapshotAsync` and `watchPollAsync`.
- Every export uses `#[napi(catch_unwind)]`.
- `open` accepts an options object or a JSON string.
- `index.d.ts` is the typed public surface and imports `types.d.ts`; `binding.d.ts` stays generated.
- `watch()` awaits `watchPollAsync()` between delays.

## Truth model

The schema, the TypeScript declarations and the .NET records all describe `WorkspaceSnapshot` and its companion results; none is a second truth model. Rust stays the source: the schema and TypeScript are generated from it, and the .NET records are checked against real snapshots.
