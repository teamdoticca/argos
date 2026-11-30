using System.Text.Json;
using System.Text.Json.Serialization;

namespace Argos;

// Typed mirror of contract/argos.schema.json (generated from the Rust types).
// Keep in sync with the schema; the NuGet smoke round-trips real snapshots through these records.

/// <summary>Serializer options matching the Argos JSON contract (camelCase, string enums).</summary>
public static class ArgosJson
{
    public static JsonSerializerOptions Options { get; } = CreateOptions();

    private static JsonSerializerOptions CreateOptions()
    {
        var options = new JsonSerializerOptions(JsonSerializerDefaults.Web);
        options.Converters.Add(new JsonStringEnumConverter(JsonNamingPolicy.CamelCase, allowIntegerValues: false));
        options.MakeReadOnly(populateMissingResolver: true);
        return options;
    }

    internal static T Deserialize<T>(string json) =>
        JsonSerializer.Deserialize<T>(json, Options)
        ?? throw new ArgosException($"native returned null for {typeof(T).Name}");

    internal static string Serialize<T>(T value) => JsonSerializer.Serialize(value, Options);
}

public enum SnapshotState { Ready, Degraded, Recovering }

public enum NodeKind { Package, GitSubmodule, ImportedFolder, OsArtifact }

public enum Confidence { High, Medium, Low }

public enum FileEventKind { FileCreated, FileModified, FileDeleted, FileRenamed, ScopeRescan }

public enum WorkspaceEventKind { WorkspaceUpdated, PackageAdded, PackageRemoved, TopologyChanged }

/// <summary>Immutable workspace snapshot: the system contract and sole business truth.</summary>
public sealed record WorkspaceSnapshot
{
    public IdentitySection Identity { get; init; } = new();
    public ModelSection Model { get; init; } = new();
    public FilesystemSection Filesystem { get; init; } = new();
    public PlanningSection Planning { get; init; } = new();
}

public sealed record IdentitySection
{
    public Guid WorkspaceId { get; init; }
    public uint SchemaVersion { get; init; }
    public ulong SnapshotVersion { get; init; }
    public ulong? PreviousSnapshotVersion { get; init; }
    public ulong ContentVersion { get; init; }
    public ulong? PreviousContentVersion { get; init; }
    public SnapshotState State { get; init; }
    public string Root { get; init; } = "";
    /// <summary>"workspace" or "filesystem".</summary>
    public string Mode { get; init; } = "workspace";
}

public sealed record ModelSection
{
    public IReadOnlyList<WorkspaceNode> Nodes { get; init; } = [];
}

public sealed record WorkspaceNode
{
    public string Id { get; init; } = "";
    public NodeKind Kind { get; init; }
    public string Root { get; init; } = "";
    public PathIdentity PathIdentity { get; init; } = new();
    public DiscoverySource Source { get; init; } = new();
    public Confidence Confidence { get; init; }
}

public sealed record PathIdentity
{
    public string Key { get; init; } = "";
    public string Display { get; init; } = "";
}

public sealed record DiscoverySource
{
    public string Provider { get; init; } = "";
    public string Manifest { get; init; } = "";
}

public sealed record FilesystemSection
{
    public bool CaseSensitive { get; init; }
    public string SymlinkMode { get; init; } = "";
    public PathSemantics Semantics { get; init; } = new();
    public IReadOnlyList<string> Artifacts { get; init; } = [];
}

public sealed record PathSemantics
{
    public bool CaseSensitive { get; init; }
    public bool FollowsSymlinks { get; init; }
    public string SymlinkPolicy { get; init; } = "follow";
}

public sealed record PlanningSection
{
    public IReadOnlyList<string> Ignores { get; init; } = [];
    public IReadOnlyList<WatchScope> Scopes { get; init; } = [];
    public PathFilterSpec Filters { get; init; } = new();
    public CoverageReport Coverage { get; init; } = new();
}

public sealed record WatchScope
{
    /// <summary>Node ID of the scope.</summary>
    public string Package { get; init; } = "";
    public string Root { get; init; } = "";
    public IReadOnlyList<string> Watch { get; init; } = [];
}

public sealed record PathFilterSpec
{
    public IReadOnlyList<string> Include { get; init; } = [];
    public IReadOnlyList<string> Exclude { get; init; } = [];
}

public sealed record CoverageReport
{
    public bool Complete { get; init; }
    public IReadOnlyList<string> Unreadable { get; init; } = [];
    public IReadOnlyList<string> SkippedLinks { get; init; } = [];
    public IReadOnlyList<string> SkippedOutsideRoot { get; init; } = [];
    public IReadOnlyList<string> Notes { get; init; } = [];
    public bool RequiresReconciliation { get; init; }
}

/// <summary>Watch event hint. Reconcile from the snapshot after <c>scopeRescan</c>.</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "stream")]
[JsonDerivedType(typeof(FileEvent), "file")]
[JsonDerivedType(typeof(WorkspaceEvent), "workspace")]
public abstract record DomainEvent;

public sealed record FileEvent : DomainEvent
{
    public FileEventKind Kind { get; init; }
    public string Path { get; init; } = "";
    public string? Node { get; init; }
    /// <summary>Scope root path, when known.</summary>
    public string? Scope { get; init; }
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? FromPath { get; init; }
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? ToPath { get; init; }
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Reason { get; init; }
}

public sealed record WorkspaceEvent : DomainEvent
{
    public WorkspaceEventKind Kind { get; init; }
    public string? Node { get; init; }
    public string? Path { get; init; }
}

public sealed record SnapshotDelta
{
    public IReadOnlyList<string> AddedNodes { get; init; } = [];
    public IReadOnlyList<string> RemovedNodes { get; init; } = [];
    public IReadOnlyList<string> ChangedScopes { get; init; } = [];
    public bool ContentChanged { get; init; }
}

public sealed record ExplainPathResult
{
    public bool Exists { get; init; }
    public string? Node { get; init; }
    public bool Watched { get; init; }
    public bool Ignored { get; init; }
    public string? Scope { get; init; }
    public string? IgnoreRule { get; init; }
    public string? IgnoreSource { get; init; }
}

public sealed record ExplainScopeResult
{
    public IReadOnlyList<string> Included { get; init; } = [];
    public IReadOnlyList<string> Excluded { get; init; } = [];
    public IReadOnlyList<string> Rules { get; init; } = [];
}

public sealed record OwnerHit
{
    public string NodeId { get; init; } = "";
    public NodeKind Kind { get; init; }
}

public sealed record HealthReport
{
    public string Status { get; init; } = "";
    public IReadOnlyList<string> Warnings { get; init; } = [];
}

public sealed record PlatformInfo
{
    public string Os { get; init; } = "";
    public string? Backend { get; init; }
    public bool CaseSensitive { get; init; }
    public string SymlinkMode { get; init; } = "";
}

public sealed record SnapshotValidation
{
    public bool Valid { get; init; }
    public IReadOnlyList<ValidationIssue> Issues { get; init; } = [];
}

public sealed record ValidationIssue
{
    public string Message { get; init; } = "";
}
