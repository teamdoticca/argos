import type {
  DomainEvent,
  ExplainPathResult,
  ExplainScopeResult,
  HealthReport,
  OpenOptions,
  OwnerHit,
  PlatformInfo,
  SnapshotDelta,
  SnapshotValidation,
  WatchScope,
  WorkspaceNode,
  WorkspaceSnapshot,
} from './types'

export type * from './types'

/** A workspace opened at a repository root. Snapshots are immutable values. */
export declare class Workspace {
  private constructor()
  /** Open synchronously. `options` is an object or its JSON text. */
  static open(root: string, options?: OpenOptions | string | null): Workspace
  /** Open on the libuv thread pool. */
  static openAsync(root: string, options?: OpenOptions | string | null): Promise<Workspace>
  get currentSnapshot(): WorkspaceSnapshot
  rebuildSnapshot(): WorkspaceSnapshot
  rebuildSnapshotAsync(): Promise<WorkspaceSnapshot>
  listNodes(): WorkspaceNode[]
  listScopes(): WatchScope[]
  findOwner(path: string): OwnerHit | null
  explainPath(path: string): ExplainPathResult
  /** Explain one scope by its node ID or root path. */
  explainScope(scope: string): ExplainScopeResult
  health(): HealthReport
  platformInfo(): PlatformInfo
  watchStart(): void
  watchStop(): void
  watchPoll(): DomainEvent[]
  /** Poll on the libuv thread pool so the event loop stays free. */
  watchPollAsync(): Promise<DomainEvent[]>
  /** Scope node IDs a change event affects (never paths). */
  getAffectedScopes(event: DomainEvent): string[]
  close(): void
}

export declare function computeDelta(
  oldSnapshot: WorkspaceSnapshot,
  newSnapshot: WorkspaceSnapshot,
): SnapshotDelta

/** Check a snapshot against the contract invariants. */
export declare function validateSnapshot(snapshot: WorkspaceSnapshot): SnapshotValidation

/**
 * Async iterator over watch events. Polls off the event loop every `intervalMs`
 * (default 50). Abort via `signal`; the watch stops when iteration ends.
 */
export declare function watch(
  workspace: Workspace,
  signal?: AbortSignal,
  intervalMs?: number,
): AsyncGenerator<DomainEvent, void, unknown>
