# Status

in_progress

Branch `feat/m31-typed-contract`, rebased on `master` after m30 merged. Implementation complete locally; PR open.

- Core: `OpenOptions::from_json`, `Workspace::explain_path`, `affected_scopes`; FFI and napi use them.
- Contract: `contract` feature derives `schemars` + `ts-rs`; `argos-contract` renders `contract/argos.schema.json` and `bindings/npm/types.d.ts` with staleness tests. Generating the types exposed that rename hints were serialized as `from_path`/`to_path` instead of the documented `fromPath`/`toPath`; fixed with `rename_all_fields`.
- Node: `Arc`-shared state, `AsyncTask` for open/rebuild/poll, every export behind a panic guard, typed `index.d.ts`, `npm run typecheck` in CI.
- .NET: `Contract.cs` records, `WorkspaceSafeHandle`, typed members plus `*Json` raw snapshot accessors.
- Evidence: Windows `scripts/verify.ps1` (97 tests); Linux `scripts/verify.ps1 -Docker` (98 tests); npm `smoke`, `smoke:watch`, `typecheck`, pack check and audit on Windows; NuGet open/watch/filesystem smokes on net8.0 and net10.0 (win-x64) from a locally packed `0.2.0-m31local1`, including snapshot round-trip and dispose-during-watch.
