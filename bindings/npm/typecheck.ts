// Compile-only usage check for the public declarations (`npm run typecheck`).
import { Workspace, computeDelta, validateSnapshot, watch } from './index.js'
import type { DomainEvent, OpenOptions, WorkspaceSnapshot } from './index.js'

export async function usage(root: string): Promise<number> {
  const options: OpenOptions = { mode: 'filesystem', include: ['**/*.md'] }
  const ws = await Workspace.openAsync(root, options)
  const snap: WorkspaceSnapshot = ws.currentSnapshot
  const state: 'ready' | 'degraded' | 'recovering' = snap.identity.state
  const version: number = snap.identity.snapshotVersion
  const next = await ws.rebuildSnapshotAsync()
  const delta = computeDelta(snap, next)
  const valid: boolean = validateSnapshot(next).valid
  const scopeIds: string[] = ws.getAffectedScopes({
    stream: 'workspace',
    kind: 'topologyChanged',
    node: null,
    path: null,
  })
  const ignored: boolean = ws.explainPath(root).ignored
  const os: string = ws.platformInfo().os
  for await (const ev of watch(ws, AbortSignal.timeout(10))) {
    const e: DomainEvent = ev
    if (e.stream === 'file') {
      const from: string | null | undefined = e.fromPath
      void from
    }
  }
  ws.close()
  void [state, delta, valid, scopeIds, ignored, os]
  return version
}
