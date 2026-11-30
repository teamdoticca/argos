# Status

done

Merged in [PR #35](https://github.com/teamdoticca/argos/pull/35) as `63b427b` on 2026-11-30, opened in parallel with m28 at the owner's request. Publication moved to the **0.2.0** release line (m28–m31).

- `argos_backend::WatchSession` owns poll → classify → rebuild/recover → re-arm → filter → enrich; `argos-ffi` and `argos-napi` keep only backend construction and serialization.
- `Workspace::file_event_eligible` applies the ignore engine in workspace mode (files and directories).
- Recovery limited to `overflow`, `watch-failed`, `root-unavailable`; topology and ignore-file edits rebuild once per poll; re-arm when watch roots change, with `scope-added` hints.
- Missing root degrades once; return emits `root-restored` after recovery and re-arm.
- `MAX_EVENT_BUFFER = 262144`; C ABI `catch_unwind` guard; `as_handle` returns a shared reference.
- `scripts/verify-linux.sh` (used by `verify.ps1 -Docker` via WSL) and `.gitattributes` LF rule for shell scripts.
- Evidence: Windows `scripts/verify.ps1` (82 tests); Linux via WSL Docker (83 tests); PR CI green on Windows/Linux/macOS (macOS CI-only).
