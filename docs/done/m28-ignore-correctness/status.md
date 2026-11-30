# Status

done

Merged in [PR #34](https://github.com/teamdoticca/argos/pull/34) as `a5be853` on 2026-11-30. Not published on its own: the owner chose to collect m28–m31 into **0.2.0**, and 0.1.12 was never published.

- `IgnoreEngine` rebuilt on the `ignore` crate: root-relative evaluation, outside-root common-ancestor handling, case folding, gitignore semantics, nested files relative to their directory, nested scan skips hard defaults.
- Ignore rules reload on `rebuild_snapshot`; ignore patterns are part of the content fingerprint.
- `PathFilter` globs are case-insensitive on insensitive volumes; `find_owner` uses component boundaries and stored identities.
- `canonicalize_lossy` resolves missing paths through their deepest existing ancestor.
- `rustix` bumped to 1.1.6 for RUSTSEC-2026-0486 (dev-only, via `tempfile`).
- Evidence: Windows `scripts/verify.ps1` (70 tests); Linux `rust:1.98.0` via WSL Docker (71 tests); PR CI green on Windows/Linux/macOS (macOS CI-only).
