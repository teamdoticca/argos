# m30 design — Discovery robustness

## Node IDs

Providers keep producing directory/file-name IDs. After all providers and dedupe by path identity, `discover_topology` groups nodes by ID. Groups of one keep their ID. In larger groups every node gets its root-relative slash path (`apps/web`); a node at the root keeps its ID; a node outside the root uses its display path. The pass is deterministic and runs once, so scopes (`package`), owners and events inherit unique IDs.

Breaking: consumers that stored a colliding ID see the path form. Unique IDs do not change.

## Degraded discovery

Providers that parse root-level manifests return `Result`. `discover_topology` wraps every provider call: on error it records `manifest-error:<manifest>: <reason>` in `TopologyResult.issues` (additive, serde-default) and continues. `build_snapshot` copies issues into `planning.coverage.notes` and marks the snapshot `degraded`. Unreadable `.sln` files skip that solution only.

## Workspace globs

`expand_workspace_globs(root, dirs, pattern)`:

- `!pattern` entries are collected first and subtract matches.
- Patterns without glob metacharacters stay exact directories (no manifest requirement, as today).
- Glob patterns compile with `globset` (`literal_separator = true`) and match root-relative directory paths from the shared walk; a match counts only when the directory has `package.json`, `package.yaml` or `package.json5`.

Breaking: `packages/*` no longer turns manifest-less folders into nodes (npm/pnpm semantics).

## Single walk

`discovery::walk::Tree::collect(root)` walks once with the existing skip list and keeps file and directory paths. Walking providers (`nested_npm`, `dotnet`, `golang`, `gradle`, `maven`, `php`, `python`, `ops`) take `&Tree`. Depth-limited document discovery keeps its own bounded walks.

## Topology manifests

`argos_core::is_topology_manifest(file_name)` covers every manifest a provider reads (npm/pnpm, Cargo, `.workspace`, `.gitmodules`, Go, Maven, Gradle, PHP, Python, .NET `*.csproj`/`*.sln`, compose, `azure.yaml`, Dockerfiles, `*.bicep`). `notify_map` uses it and now emits the file event next to `topologyChanged`, so consumers keep per-file signals.

## Case probe

`detect_case_sensitivity` no longer creates files. On macOS (and as a fallback elsewhere) it flips the case of the root's own name, or of an existing entry inside the root, and checks whether the flipped path resolves to the same file (`same dev+inode`). If nothing can be probed it keeps the platform default (Windows and macOS insensitive, Linux sensitive).
