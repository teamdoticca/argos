# Status

done

Merged in [PR #37](https://github.com/teamdoticca/argos/pull/37) as `386e872` on 2026-11-30. Ships in the **0.2.0** release line (m28–m31).

- Unique node IDs: colliding IDs become root-relative paths after discovery (`disambiguate_ids`).
- Provider failures become `TopologyResult.issues` → `manifest-error:` coverage notes and `degraded` state; unreadable `.sln` files are skipped individually.
- `expand_workspace_globs` uses `globset` over the shared walk: `*`, `**`, negations; glob matches require `package.json`/`package.yaml`/`package.json5`.
- `walk::Tree::collect` runs once per discovery; eight walking providers take `&Tree`.
- `is_topology_manifest` in core drives watch hints (topology hint + file event); `workspace_watch_roots` gives Linux/macOS the root manifest/ignore-file watch Windows already had.
- `detect_case_sensitivity` probes by flipping a name's case and comparing inodes; no files written.
- Evidence: Windows `scripts/verify.ps1` (88 tests); Linux `scripts/verify.ps1 -Docker` (89 tests). On `master`, 3 of the new tests fail (IDs, malformed manifests, globs); the probe test passes there on Windows because the old bug was macOS-only, so macOS CI is its real check. PR CI green on Windows/Linux/macOS.
