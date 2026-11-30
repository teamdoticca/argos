# Status

in_progress

Branch `fix/m28-ignore-correctness`. Implementation complete and version **0.1.12** prepared; awaiting PR CI on Windows/Linux/macOS and owner-authorized publish.

- `IgnoreEngine` rebuilt on the `ignore` crate: root-relative evaluation, outside-root common-ancestor handling, case folding, gitignore semantics, nested files relative to their directory, nested scan skips hard defaults.
- Ignore rules reload on `rebuild_snapshot`; ignore patterns are part of the content fingerprint.
- `PathFilter` globs are case-insensitive on insensitive volumes; `find_owner` uses component boundaries and stored identities.
- `canonicalize_lossy` resolves missing paths through their deepest existing ancestor.
- Local Windows gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace --locked` (70 tests, 11 new in `crates/argos-core/tests/ignore_correctness.rs`). Docker unavailable locally; Linux/macOS evidence comes from PR CI.
