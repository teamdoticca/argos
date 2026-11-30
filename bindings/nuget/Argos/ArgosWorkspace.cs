using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Argos;

/// <summary>
/// A workspace opened at a repository root. Members return typed records from
/// <see cref="ArgosJson"/>; snapshots are immutable values.
/// </summary>
/// <remarks>
/// The native handle is a <see cref="SafeHandle"/>: calls may run concurrently, and
/// <see cref="Dispose"/> waits for in-flight native calls before freeing. Calls after
/// disposal throw <see cref="ObjectDisposedException"/>.
/// </remarks>
public sealed class ArgosWorkspace : IAsyncDisposable, IDisposable
{
    private readonly WorkspaceSafeHandle _handle;

    private ArgosWorkspace(WorkspaceSafeHandle handle) => _handle = handle;

    /// <summary>Open on the thread pool. Pass null options for workspace mode.</summary>
    public static Task<ArgosWorkspace> OpenAsync(string root, OpenOptions? options = null, CancellationToken ct = default) =>
        Task.Run(() => Open(root, options), ct);

    /// <summary>Open on the thread pool with raw options JSON.</summary>
    public static Task<ArgosWorkspace> OpenAsync(string root, string? optionsJson, CancellationToken ct = default) =>
        Task.Run(() => Open(root, optionsJson), ct);

    public static ArgosWorkspace Open(string root, OpenOptions? options = null) =>
        Open(root, options?.ToJson());

    /// <summary>Open with raw options JSON. Malformed JSON throws <see cref="ArgosException"/>.</summary>
    public static ArgosWorkspace Open(string root, string? optionsJson)
    {
        ArgumentNullException.ThrowIfNull(root);
        var rc = Native.argos_workspace_open(root, string.IsNullOrEmpty(optionsJson) ? "{}" : optionsJson, out var handle);
        if (rc != 0 || handle.IsInvalid)
        {
            var error = Native.LastError();
            handle.Dispose();
            throw new ArgosException(error);
        }
        return new ArgosWorkspace(handle);
    }

    /// <summary>The latest immutable snapshot.</summary>
    public WorkspaceSnapshot CurrentSnapshot => ArgosJson.Deserialize<WorkspaceSnapshot>(CurrentSnapshotJson);

    /// <summary>The latest snapshot as contract JSON.</summary>
    public string CurrentSnapshotJson => Call(Native.argos_workspace_current_snapshot);

    public WorkspaceSnapshot RebuildSnapshot() => ArgosJson.Deserialize<WorkspaceSnapshot>(RebuildSnapshotJson());

    public string RebuildSnapshotJson() => Call(Native.argos_workspace_rebuild_snapshot);

    public Task<WorkspaceSnapshot> RebuildSnapshotAsync(CancellationToken ct = default) =>
        Task.Run(RebuildSnapshot, ct);

    public ExplainPathResult ExplainPath(string path) =>
        ArgosJson.Deserialize<ExplainPathResult>(Call(Native.argos_explain_path, path));

    /// <summary>Explain one scope by its node ID or root path.</summary>
    public ExplainScopeResult ExplainScope(string scope) =>
        ArgosJson.Deserialize<ExplainScopeResult>(Call(Native.argos_explain_scope, scope));

    /// <summary>The node that owns <paramref name="path"/>, or null.</summary>
    public OwnerHit? FindOwner(string path) =>
        System.Text.Json.JsonSerializer.Deserialize<OwnerHit?>(Call(Native.argos_find_owner, path), ArgosJson.Options);

    public IReadOnlyList<WatchScope> ListScopes() =>
        ArgosJson.Deserialize<List<WatchScope>>(Call(Native.argos_list_scopes));

    public IReadOnlyList<WorkspaceNode> ListNodes() =>
        ArgosJson.Deserialize<List<WorkspaceNode>>(Call(Native.argos_list_nodes));

    public HealthReport Health() => ArgosJson.Deserialize<HealthReport>(Call(Native.argos_workspace_health));

    public PlatformInfo PlatformInfo() => ArgosJson.Deserialize<PlatformInfo>(Call(Native.argos_platform_info));

    /// <summary>Scope node IDs a change event affects (never paths).</summary>
    public IReadOnlyList<string> GetAffectedScopes(DomainEvent changeEvent) =>
        GetAffectedScopes(ArgosJson.Serialize(changeEvent));

    /// <summary>Scope node IDs for a change event given as contract JSON.</summary>
    public IReadOnlyList<string> GetAffectedScopes(string changeEventJson) =>
        ArgosJson.Deserialize<List<string>>(Call(Native.argos_get_affected_scopes, changeEventJson));

    public static SnapshotDelta ComputeDelta(WorkspaceSnapshot oldSnapshot, WorkspaceSnapshot newSnapshot) =>
        ComputeDelta(ArgosJson.Serialize(oldSnapshot), ArgosJson.Serialize(newSnapshot));

    public static SnapshotDelta ComputeDelta(string oldSnapshotJson, string newSnapshotJson)
    {
        var rc = Native.argos_compute_delta(oldSnapshotJson, newSnapshotJson, out var ptr);
        if (rc != 0) throw new ArgosException(Native.LastError());
        return ArgosJson.Deserialize<SnapshotDelta>(Native.TakeString(ptr));
    }

    /// <summary>Check a snapshot against the contract invariants.</summary>
    public static SnapshotValidation ValidateSnapshot(WorkspaceSnapshot snapshot) =>
        ValidateSnapshot(ArgosJson.Serialize(snapshot));

    public static SnapshotValidation ValidateSnapshot(string snapshotJson)
    {
        var rc = Native.argos_snapshot_validate(snapshotJson, out var ptr);
        if (rc != 0) throw new ArgosException(Native.LastError());
        return ArgosJson.Deserialize<SnapshotValidation>(Native.TakeString(ptr));
    }

    /// <summary>
    /// Watch filesystem/workspace changes until <paramref name="ct"/> is cancelled. Events are
    /// hints, not a durable audit log; after <c>scopeRescan</c> reconcile from
    /// <see cref="CurrentSnapshot"/>. Disposing the workspace ends the watch with
    /// <see cref="ObjectDisposedException"/>.
    /// </summary>
    public async IAsyncEnumerable<DomainEvent> WatchAsync(
        [EnumeratorCancellation] CancellationToken ct = default,
        int pollIntervalMs = 50)
    {
        Check(Native.argos_watch_start(_handle));
        try
        {
            while (!ct.IsCancellationRequested)
            {
                var json = Call(Native.argos_watch_poll);
                foreach (var ev in ArgosJson.Deserialize<List<DomainEvent>>(json))
                    yield return ev;
                await Task.Delay(pollIntervalMs, ct).ConfigureAwait(false);
            }
        }
        finally
        {
            if (!_handle.IsClosed)
            {
                try { Native.argos_watch_stop(_handle); }
                catch (ObjectDisposedException) { }
            }
        }
    }

    public void Dispose() => _handle.Dispose();

    public ValueTask DisposeAsync()
    {
        Dispose();
        return ValueTask.CompletedTask;
    }

    private delegate int OutCall(WorkspaceSafeHandle handle, out IntPtr json);

    private delegate int OutCallWithArg(WorkspaceSafeHandle handle, string arg, out IntPtr json);

    private string Call(OutCall call)
    {
        Check(call(_handle, out var ptr));
        return Native.TakeString(ptr);
    }

    private string Call(OutCallWithArg call, string arg)
    {
        ArgumentNullException.ThrowIfNull(arg);
        Check(call(_handle, arg, out var ptr));
        return Native.TakeString(ptr);
    }

    private void Check(int rc)
    {
        if (rc != 0) throw new ArgosException(Native.LastError());
    }
}

public sealed class ArgosException : Exception
{
    public ArgosException(string message) : base(message) { }
}

/// <summary>Owns one native workspace handle; freed once, after in-flight calls return.</summary>
internal sealed class WorkspaceSafeHandle : SafeHandle
{
    public WorkspaceSafeHandle() : base(IntPtr.Zero, ownsHandle: true) { }

    public override bool IsInvalid => handle == IntPtr.Zero;

    protected override bool ReleaseHandle()
    {
        Native.argos_workspace_free(handle);
        return true;
    }
}

internal static class Native
{
    private const string Lib = "argos_ffi";

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_workspace_open([MarshalAs(UnmanagedType.LPUTF8Str)] string root, [MarshalAs(UnmanagedType.LPUTF8Str)] string optionsJson, out WorkspaceSafeHandle outWorkspace);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern void argos_workspace_free(IntPtr workspace);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_workspace_current_snapshot(WorkspaceSafeHandle workspace, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_workspace_rebuild_snapshot(WorkspaceSafeHandle workspace, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_snapshot_validate([MarshalAs(UnmanagedType.LPUTF8Str)] string snapshotJson, out IntPtr outReport);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_explain_path(WorkspaceSafeHandle workspace, [MarshalAs(UnmanagedType.LPUTF8Str)] string path, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_explain_scope(WorkspaceSafeHandle workspace, [MarshalAs(UnmanagedType.LPUTF8Str)] string scope, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_find_owner(WorkspaceSafeHandle workspace, [MarshalAs(UnmanagedType.LPUTF8Str)] string path, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_list_scopes(WorkspaceSafeHandle workspace, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_list_nodes(WorkspaceSafeHandle workspace, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_workspace_health(WorkspaceSafeHandle workspace, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_platform_info(WorkspaceSafeHandle workspace, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_compute_delta([MarshalAs(UnmanagedType.LPUTF8Str)] string oldJson, [MarshalAs(UnmanagedType.LPUTF8Str)] string newJson, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_get_affected_scopes(WorkspaceSafeHandle workspace, [MarshalAs(UnmanagedType.LPUTF8Str)] string eventJson, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_watch_start(WorkspaceSafeHandle workspace);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_watch_stop(WorkspaceSafeHandle workspace);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_watch_poll(WorkspaceSafeHandle workspace, out IntPtr outJson);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern int argos_last_error(out IntPtr outMsg);

    [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
    public static extern void argos_string_free(IntPtr s);

    public static string TakeString(IntPtr ptr)
    {
        if (ptr == IntPtr.Zero) return string.Empty;
        try
        {
            return Marshal.PtrToStringUTF8(ptr) ?? string.Empty;
        }
        finally
        {
            argos_string_free(ptr);
        }
    }

    public static string LastError()
    {
        if (argos_last_error(out var ptr) != 0) return "unknown error";
        return TakeString(ptr);
    }
}
