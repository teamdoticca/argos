using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Nodes;
using Argos;

static int Fail(string message)
{
    Console.Error.WriteLine("SMOKE FAIL: " + message);
    return 1;
}

static string? FindFixtureFrom(string start)
{
    var dir = new DirectoryInfo(start);
    while (dir is not null)
    {
        var candidate = Path.Combine(dir.FullName, "fixtures", "small-pnpm");
        if (Directory.Exists(candidate))
        {
            return candidate;
        }
        dir = dir.Parent;
    }
    return null;
}

static async Task<int> RunOpenSmokeAsync(string root)
{
    Console.WriteLine($"SMOKE OpenAsync({root})");

    await using var workspace = await ArgosWorkspace.OpenAsync(root);
    var snapshot = workspace.CurrentSnapshot;
    if (snapshot.Identity.State != SnapshotState.Ready)
    {
        return Fail($"unexpected state {snapshot.Identity.State}");
    }

    // The typed records must carry every contract field: re-serializing equals the native JSON.
    var raw = JsonNode.Parse(workspace.CurrentSnapshotJson);
    var roundTrip = JsonNode.Parse(JsonSerializer.Serialize(snapshot, ArgosJson.Options));
    if (!JsonNode.DeepEquals(raw, roundTrip))
    {
        return Fail("WorkspaceSnapshot record does not round-trip the native JSON");
    }

    var scopes = workspace.ListScopes();
    var nodes = workspace.ListNodes();
    if (scopes.Count == 0) return Fail("ListScopes returned empty list");
    if (nodes.Count == 0) return Fail("ListNodes returned empty list");

    if (!ArgosWorkspace.ValidateSnapshot(snapshot).Valid) return Fail("ValidateSnapshot reported invalid");

    var rebuilt = await workspace.RebuildSnapshotAsync();
    var delta = ArgosWorkspace.ComputeDelta(snapshot, rebuilt);
    if (delta.ContentChanged || delta.AddedNodes.Count != 0) return Fail("rebuild without change produced a delta");

    var scope = workspace.ExplainScope(scopes[0].Package);
    if (!scope.Included.SequenceEqual(scopes[0].Watch)) return Fail("ExplainScope(id) mismatch");
    if (!workspace.ExplainScope(scopes[0].Root).Included.SequenceEqual(scope.Included))
        return Fail("ExplainScope(root) mismatch");

    var info = workspace.PlatformInfo();
    if (string.IsNullOrEmpty(info.Os)) return Fail("PlatformInfo.Os empty");

    var ignored = workspace.ExplainPath(Path.Combine(root, "node_modules", "x", "index.js"));
    if (!ignored.Ignored || ignored.IgnoreRule is null || ignored.IgnoreSource is null)
        return Fail("ExplainPath did not report the ignore rule");

    if (workspace.FindOwner(nodes[0].Root)?.NodeId != nodes[0].Id) return Fail("FindOwner mismatch");
    if (workspace.Health().Status.Length == 0) return Fail("Health status empty");

    var fileEvent = new FileEvent
    {
        Kind = FileEventKind.FileModified,
        Path = Path.Combine(scopes[0].Root, "x.ts"),
        Scope = scopes[0].Root,
    };
    var affected = workspace.GetAffectedScopes(fileEvent);
    if (affected.Count != 1 || affected[0] != scopes[0].Package)
        return Fail($"GetAffectedScopes returned [{string.Join(",", affected)}], expected scope id");
    var all = workspace.GetAffectedScopes(new WorkspaceEvent { Kind = WorkspaceEventKind.TopologyChanged });
    if (!all.SequenceEqual(scopes.Select(s => s.Package).Distinct())) return Fail("workspace event must affect every scope");

    try
    {
        ArgosWorkspace.Open(root, "{invalid");
        return Fail("malformed options JSON must fail Open");
    }
    catch (ArgosException ex) when (ex.Message.StartsWith("parse error", StringComparison.Ordinal)) { }

    var disposed = await ArgosWorkspace.OpenAsync(root);
    disposed.Dispose();
    disposed.Dispose();
    try
    {
        _ = disposed.CurrentSnapshot;
        return Fail("calls after Dispose must throw");
    }
    catch (ObjectDisposedException) { }

    Console.WriteLine($"SMOKE OK scopes={scopes.Count} nodes={nodes.Count}");
    return 0;
}

static async Task<int> RunWatchSmokeAsync()
{
    var tmp = Path.Combine(Path.GetTempPath(), "argos-nuget-smoke-" + Guid.NewGuid().ToString("n"));
    Directory.CreateDirectory(tmp);
    Console.WriteLine($"SMOKE watch root={tmp}");

    try
    {
        var git = Process.Start(new ProcessStartInfo
        {
            FileName = "git",
            Arguments = "init",
            WorkingDirectory = tmp,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            UseShellExecute = false,
        });
        if (git is null)
        {
            return Fail("failed to start git init");
        }
        await git.WaitForExitAsync();
        if (git.ExitCode != 0)
        {
            return Fail($"git init failed: {await git.StandardError.ReadToEndAsync()}");
        }

        await File.WriteAllTextAsync(
            Path.Combine(tmp, "package.json"),
            """{"name":"argos-smoke","private":true}""");

        await using var workspace = await ArgosWorkspace.OpenAsync(tmp);
        if (workspace.ListScopes().Count == 0)
        {
            return Fail("ListScopes returned empty list in watch smoke");
        }

        using var cts = new CancellationTokenSource(TimeSpan.FromSeconds(45));
        var gotEvent = false;
        var watchTask = Task.Run(async () =>
        {
            await foreach (var _ in workspace.WatchAsync(cts.Token))
            {
                gotEvent = true;
                cts.Cancel();
                break;
            }
        }, CancellationToken.None);

        await Task.Delay(750, CancellationToken.None);
        var trigger = Path.Combine(tmp, "argos-smoke-trigger.txt");
        await File.WriteAllTextAsync(trigger, DateTime.UtcNow.ToString("O"));

        try
        {
            await watchTask;
        }
        catch (OperationCanceledException)
        {
            // expected when we cancel after first event or timeout
        }

        if (!gotEvent)
        {
            return Fail("WatchAsync produced no event after file change (timeout)");
        }

        // Disposing while a watch runs is safe: the enumerator ends with ObjectDisposedException.
        var other = await ArgosWorkspace.OpenAsync(tmp);
        var running = Task.Run(async () =>
        {
            await foreach (var _ in other.WatchAsync(CancellationToken.None)) { }
        });
        await Task.Delay(200);
        other.Dispose();
        try
        {
            await running.WaitAsync(TimeSpan.FromSeconds(10));
            return Fail("WatchAsync kept running after Dispose");
        }
        catch (ObjectDisposedException) { }

        Console.WriteLine("SMOKE WATCH OK");
        return 0;
    }
    finally
    {
        try
        {
            Directory.Delete(tmp, recursive: true);
        }
        catch
        {
            // best-effort cleanup
        }
    }
}

static async Task<int> RunFilesystemSmokeAsync()
{
    var tmp = Path.Combine(Path.GetTempPath(), "argos-nuget-fs-" + Guid.NewGuid().ToString("n"));
    Directory.CreateDirectory(Path.Combine(tmp, "Artist"));
    await File.WriteAllTextAsync(Path.Combine(tmp, "Artist", "a.flac"), "x");
    Console.WriteLine($"SMOKE filesystem OpenAsync({tmp})");
    try
    {
        await using var workspace = await ArgosWorkspace.OpenAsync(
            tmp,
            OpenOptions.Filesystem(exclude: new[] { "**/*.partial" }));
        var snapshot = workspace.CurrentSnapshot;
        if (snapshot.Identity.Mode != "filesystem")
        {
            return Fail("identity.mode != filesystem");
        }
        if (!snapshot.Planning.Coverage.RequiresReconciliation)
        {
            return Fail("filesystem open must require reconciliation (startup-gap)");
        }
        if (workspace.ListScopes().Count != 1)
        {
            return Fail("expected single filesystem-root scope");
        }
        if (!workspace.ExplainPath(Path.Combine(tmp, "Artist", "a.partial")).Ignored)
        {
            return Fail("filesystem ExplainPath must apply the exclude filter");
        }

        using var cts = new CancellationTokenSource(TimeSpan.FromSeconds(5));
        var saw = false;
        var watchTask = Task.Run(async () =>
        {
            await foreach (var _ in workspace.WatchAsync(cts.Token))
            {
                saw = true;
                cts.Cancel();
                break;
            }
        });
        await Task.Delay(300);
        await File.WriteAllTextAsync(Path.Combine(tmp, "Artist", "a.flac"), "y");
        try { await watchTask; } catch (OperationCanceledException) { }
        if (!saw)
        {
            return Fail("filesystem WatchAsync produced no event");
        }
        Console.WriteLine("SMOKE FILESYSTEM OK");
        return 0;
    }
    finally
    {
        try { Directory.Delete(tmp, recursive: true); } catch { }
    }
}

var watch = args.Any(a => string.Equals(a, "--watch", StringComparison.OrdinalIgnoreCase));
var filesystem = args.Any(a => string.Equals(a, "--filesystem", StringComparison.OrdinalIgnoreCase));
if (watch)
{
    return await RunWatchSmokeAsync();
}
if (filesystem)
{
    return await RunFilesystemSmokeAsync();
}

var pathArgs = args.Where(a => !a.StartsWith("--", StringComparison.Ordinal)).ToArray();
var root = pathArgs.Length > 0
    ? Path.GetFullPath(pathArgs[0])
    : FindFixtureFrom(Directory.GetCurrentDirectory())
        ?? FindFixtureFrom(AppContext.BaseDirectory)
        ?? "";

if (string.IsNullOrWhiteSpace(root) || !Directory.Exists(root))
{
    return Fail($"fixture path does not exist: '{root}'. Pass fixtures/small-pnpm explicitly.");
}

return await RunOpenSmokeAsync(root);
