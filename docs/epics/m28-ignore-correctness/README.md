# m28 — Ignore correctness

**Status:** in_progress

## Goal

Make ignore and ownership answers correct regardless of where the workspace lives on disk and of filesystem case sensitivity. Today an ancestor directory named like a hard default (`build`, `dist`, `target`, `vendor`, `.cache`, …) marks the whole workspace as ignored, uppercase ignore patterns never match on case-insensitive volumes, gitignore semantics are approximated, and `find_owner` matches on bare string prefixes.

## Acceptance criteria

- [x] Ignore evaluation uses paths relative to the workspace root; ancestor directories of the root never influence the answer
- [x] Paths outside the root (for example `.workspace` imports) only consider components below their common ancestor with the root
- [x] Hard defaults match path components case-insensitively on case-insensitive volumes (for example `Pods`)
- [x] `.gitignore`, `.ignore` and `.cursorignore` use real gitignore semantics via the existing `ignore` crate: anchoring, negation, directory-only patterns, contents of ignored directories, case folding
- [x] Nested `.gitignore` files apply relative to their own directory; deeper files take precedence; the nested scan skips hard-default directories
- [x] Ignore rules are reloaded on `rebuild_snapshot`; changed rules count as a content change
- [x] Filesystem-mode include/exclude globs honor case-insensitive volumes
- [x] `find_owner` respects path-component boundaries and reuses stored node identities
- [x] Regression tests for every item above; `cargo fmt`, `clippy -D warnings` and `cargo test --workspace` green
- [x] Version prepared as **0.1.12**; changelog updated in English
- [ ] Owner-authorized publish and tag `v0.1.12`

## Non-goals

- Filtering watch events through the ignore engine or re-arming watchers (m29 watch pipeline)
- Node ID uniqueness, discovery performance and malformed-manifest degradation (m30)
- Changing the `planning.ignores` string format or `schemaVersion`
