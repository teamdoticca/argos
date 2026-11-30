# Status

in_progress

Branch `fix/m28-ignore-correctness`. Implementation complete and version **0.1.12** prepared; PR [#34](https://github.com/teamdoticca/argos/pull/34) CI green on Windows/Linux/macOS and merged as `a5be853`; awaiting owner-authorized publish.

- `IgnoreEngine` rebuilt on the `ignore` crate: root-relative evaluation, outside-root common-ancestor handling, case folding, gitignore semantics, nested files relative to their directory, nested scan skips hard defaults.
- Ignore rules reload on `rebuild_snapshot`; ignore patterns are part of the content fingerprint.
- `PathFilter` globs are case-insensitive on insensitive volumes; `find_owner` uses component boundaries and stored identities.
- `canonicalize_lossy` resolves missing paths through their deepest existing ancestor.
- Local Windows gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace --locked` (70 tests, 11 new in `crates/argos-core/tests/ignore_correctness.rs`).
- Local Linux gates (2026-11-30): same commands in `rust:1.98.0` via Docker in WSL Ubuntu-24.04 (kernel 6.18 WSL2, case-sensitive ext4), 71 tests including the 11 ignore-correctness and 3 inotify integration tests.
- macOS: PR CI only (`Rust (macos-latest)` and darwin-arm64 napi build passed).
- `rustix` bumped to 1.1.6 for RUSTSEC-2026-0486 (dev-only, via `tempfile`).
