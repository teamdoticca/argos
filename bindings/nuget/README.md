# Argos NuGet package

.NET wrapper over the Argos C ABI (`argos_ffi` cdylib).

## Usage

```csharp
await using var workspace = await ArgosWorkspace.OpenAsync(repoPath);
WorkspaceSnapshot snapshot = workspace.CurrentSnapshot;
Console.WriteLine($"{snapshot.Identity.State}: {snapshot.Model.Nodes.Count} nodes");
await foreach (var change in workspace.WatchAsync(ct))
{
    if (change is FileEvent { Kind: FileEventKind.ScopeRescan })
        snapshot = workspace.CurrentSnapshot; // reconcile
    var affected = workspace.GetAffectedScopes(change); // scope node IDs
}
```

Members return typed records (`WorkspaceSnapshot`, `DomainEvent`, `ExplainPathResult`, `ExplainScopeResult`, `PlatformInfo`, `SnapshotValidation`, …) that mirror [`contract/argos.schema.json`](../../contract/argos.schema.json). Use `CurrentSnapshotJson` / `RebuildSnapshotJson()` for raw contract JSON and `ArgosJson.Options` to (de)serialize the records yourself. The native handle is a `SafeHandle`: calls may run concurrently, `Dispose` waits for in-flight native calls, and later calls throw `ObjectDisposedException`.

Filesystem-only mode (explicit media/library roots; no software topology discovery):

```csharp
await using var library = await ArgosWorkspace.OpenAsync(
    mediaRoot,
    OpenOptions.Filesystem(
        symlinkMode: "nofollow",
        include: new[] { "**/*.flac", "**/*.mp3" },
        exclude: new[] { "**/*.partial", "staging/**" }));
// Inspect CurrentSnapshot.Identity.Mode, .Planning.Coverage and .Planning.Filters.
// Cancel WatchAsync with a CancellationToken; disposing mid-watch ends it with ObjectDisposedException.
```

## Install (public)

```bash
dotnet add package Argos
```

Gallery: https://www.nuget.org/packages/Argos

Publish or run the host with a supported RID so native assets resolve:

```bash
dotnet publish -r osx-arm64
dotnet publish -r linux-x64
dotnet publish -r win-x64
```

## Pack (local)

Host RID only (default):

```powershell
pwsh ./scripts/pack-nuget.ps1
# or: pwsh ./scripts/pack-nuget.ps1 -Rids win-x64
```

Assemble a multi-RID package from prebuilt natives (CI):

```powershell
pwsh ./scripts/pack-nuget.ps1 -SkipBuild -StageFrom artifacts/natives `
  -RequireRids win-x64,osx-arm64,linux-x64,osx-x64,linux-arm64
```

Produces `artifacts/nuget/Argos.<version>.nupkg` with managed assemblies for `net8.0`, `net9.0`, and `net10.0`, plus RID natives below.

The managed wrapper is public strong-name signed for C# consumers that require a strong-named dependency. This is assembly signing, not NuGet author signing.

Managed wrapper uses `DllImport("argos_ffi")`. On Unix the CLR loads `libargos_ffi.so` / `libargos_ffi.dylib`. On Windows the packaged name must **not** be `argos.dll` (collides with managed `Argos.dll`).

Natives are **never** committed. Smoke: `bindings/nuget/smoke/` (`--watch` for watch events).

## Supported RIDs

| RID | Native filename | Notes |
|-----|-----------------|-------|
| `win-x64` | `argos_ffi.dll` | Required |
| `osx-arm64` | `libargos_ffi.dylib` | Apple Silicon |
| `osx-x64` | `libargos_ffi.dylib` | Intel Mac — built + packed; PR smoke deferred (no dedicated Intel runner) |
| `linux-x64` | `libargos_ffi.so` | **glibc** (`x86_64-unknown-linux-gnu`) |
| `linux-arm64` | `libargos_ffi.so` | **glibc** (`aarch64-unknown-linux-gnu`) |

**Not in this package:** `linux-musl-*` / Alpine (deferred), Windows ARM (optional later).

## Publish

CI workflow: `.github/workflows/pack-nuget.yml`

Matrix builds each RID native → one multi-RID nupkg → smoke per RID → publish.

| Trigger | Pack + smoke | GitHub Packages | nuget.org |
|---------|--------------|-----------------|-----------|
| Push to `master` / PR | yes | yes on main (`{base}.{run}`) | no |
| Tag `v*` | yes | yes (tag version) | no |
| `workflow_dispatch` `registry=github` | yes | yes | no |
| `workflow_dispatch` `registry=nugetorg` | yes | no | yes (exact `{base}`, OIDC) |
| `workflow_dispatch` `registry=both` | yes | yes | yes |

nuget.org uses **Trusted Publishing** (`NuGet/login@v1`). See [nugetorg-prep.md](../../docs/done/m19-nuget-org-publish/nugetorg-prep.md).

### Dogfood feed (optional)

```text
https://nuget.pkg.github.com/teamdoticca/index.json
```

Needs a GitHub PAT with `read:packages`.

## Versioning

Patch releases for packaging/native rebuilds; minor bumps when the public managed API or C ABI changes (0.2.0 introduced the typed API).

Watching is always optional — Product 1 (Workspace Intelligence) works without `WatchAsync`.
