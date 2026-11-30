# Design — ignore correctness

## Problem

`IgnoreEngine` (0.1.11) translated ignore files into `globset` patterns such as `**/build/**` and matched them against **absolute** paths. Consequences:

1. A workspace under `/home/me/build/repo` or `~/.cache/clones/repo` had every path ignored. The planner then dropped source directories and the `"."` fallback, leaving scopes that watch manifests only.
2. On case-insensitive volumes the candidate path was lower-cased but patterns were not, so `Pods`, `*.LOG` or `Debug/` never matched. Filesystem-mode filters had the same defect.
3. Gitignore translation was approximate: negations were dropped, `/out` became `**/out` (unanchored, and its contents were not ignored), nested files were joined as `**/prefix/line`.
4. `find_owner` used `starts_with` on identity keys without a component boundary and re-canonicalized every node per call.

## Approach

### Root-relative evaluation

`IgnoreEngine` keeps the canonical root. Each query is normalized to a `/`-separated relative path:

- relative inputs are treated as root-relative;
- absolute inputs are compared to the root lexically (case-folded when insensitive), then after canonicalization;
- inputs outside the root are reduced to the components below their longest common ancestor with the root. Only hard defaults apply to them; gitignore files do not.

### Matching order

1. Hard defaults: any relative component equal to a hard-default name (ASCII case-insensitive on insensitive volumes) → ignored. Hard defaults cannot be negated.
2. Gitignore matchers built with `ignore::gitignore::GitignoreBuilder` (`case_insensitive` on insensitive volumes): root `.gitignore`, `.ignore`, `.cursorignore`, then nested `.gitignore` files sorted by depth. Each matcher evaluates `matched_path_or_any_parents` against the path relative to its own directory. The last non-`None` match wins (`Ignore` → ignored, `Whitelist` → not ignored).

The nested scan keeps its existing depth limit and now skips hard-default directories, so it no longer descends into `node_modules`.

### Snapshot contract

`planning.ignores` keeps its existing descriptive strings (`**/node_modules/**`, translated ignore lines). Evaluation no longer depends on them. `explainPath.ignoreRule` now reports the original ignore line (or the hard-default pattern) and `ignoreSource` its origin. `schemaVersion` stays 1.

### Reload

`Workspace` stores the engine behind a lock and rebuilds it in `rebuild_snapshot`. The content fingerprint includes ignore patterns so rule changes bump `contentVersion`.

### Filters and ownership

`PathFilter` builds globs with `GlobBuilder::case_insensitive`. `find_owner` compares the target key with each node's stored `path_identity.key` using `key == root || key.starts_with(root + "/")`.

## Snapshot truth

No new public state. The ignore engine remains an implementation detail behind `WorkspaceSnapshot`.
