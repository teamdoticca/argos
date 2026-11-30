# Status

in_progress

Branch `feat/m29-watch-pipeline`, opened at the owner's request while m28 awaited release, rebased onto `master` after m28 [PR #34](https://github.com/teamdoticca/argos/pull/34) merged. Implementation complete; PR against `master` awaiting CI.

- `argos_backend::WatchSession` owns poll → classify → rebuild/recover → re-arm → filter → enrich; `argos-ffi` and `argos-napi` keep only backend construction and serialization.
- `Workspace::file_event_eligible` applies the ignore engine in workspace mode (files and directories).
- Recovery limited to `overflow`, `watch-failed`, `root-unavailable`; topology and ignore-file edits rebuild once per poll; re-arm when watch roots change, with `scope-added` hints.
- Missing root degrades once; return emits `root-restored` after recovery and re-arm.
- `MAX_EVENT_BUFFER = 262144`; C ABI `catch_unwind` guard; `as_handle` returns a shared reference.
- Local Windows gates: `scripts/verify.ps1` green (82 tests; 10 new in `crates/argos-backend/tests/watch_session.rs`, 2 in `argos-ffi`).
- Local Linux gates (2026-11-30): fmt, clippy `-D warnings` and `cargo test --workspace --locked` in `rust:1.98.0` via Docker in WSL Ubuntu-24.04, 83 tests including the inotify integration tests.
- macOS: PR CI only.
- Owner decision (2026-11-30): m29 ships together with m28 in **0.1.12**; changelog entries moved into the 0.1.12 section.
