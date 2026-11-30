//! Argos core — workspace intelligence engine.
//!
//! `WorkspaceSnapshot` is the system contract and sole business truth.

mod delta;
mod diagnostics;
mod discovery;
mod error;
mod events;
mod ignore_engine;
mod model;
mod path_filter;
mod path_identity;
mod planner;
mod snapshot;
mod workspace;

pub use delta::{compute_delta, SnapshotDelta};
pub use diagnostics::{
    affected_scopes, explain_path, explain_scope, find_owner, list_nodes, list_scopes,
    platform_info, snapshot_validate, workspace_health, ExplainPathResult, ExplainScopeResult,
    HealthReport, OwnerHit, PlatformInfo, SnapshotValidation, Stats, ValidationIssue,
};
pub use discovery::{
    discover_filesystem_root, discover_topology, is_topology_manifest, FilesystemDiscovery,
    SymlinkPolicy,
};
pub use error::{ArgosError, Result};
pub use events::{DomainEvent, FileEventKind, WorkspaceEventKind};
pub use ignore_engine::{hard_default_names, IgnoreEngine};
pub use model::{Confidence, DiscoverySource, NodeKind, TopologyResult, WorkspaceNode};
pub use path_filter::{PathFilter, PathFilterSpec};
pub use path_identity::{
    detect_case_sensitivity, is_path_within_root, PathIdentity, PathSemantics,
};
pub use planner::{absolute_watch_paths, apply_planner, plan_scopes, WatchScope};
pub use snapshot::{
    CoverageReport, FilesystemSection, IdentitySection, ModelSection, PlanningSection,
    SnapshotState, WorkspaceSnapshot, SCHEMA_VERSION,
};
pub use workspace::{
    DiscoveryMode, OpenOptions, Workspace, DEFAULT_FILESYSTEM_EVENT_BUFFER, MAX_EVENT_BUFFER,
};
