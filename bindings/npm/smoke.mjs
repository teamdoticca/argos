#!/usr/bin/env node
/**
 * Smoke: Open fixtures/small-pnpm → non-empty nodes and scopes.
 * Usage: node smoke.mjs [fixtureRoot]
 */
import { createRequire } from 'module'
import { dirname, join, resolve } from 'path'
import { fileURLToPath } from 'url'
import { existsSync } from 'fs'
import assert from 'node:assert/strict'

const require = createRequire(import.meta.url)
const { Workspace, computeDelta, validateSnapshot } = require('./index.js')

const here = dirname(fileURLToPath(import.meta.url))
const defaultFixture = resolve(here, '../../fixtures/small-pnpm')
const root = resolve(process.argv[2] || defaultFixture)

if (!existsSync(root)) {
  console.error('SMOKE FAIL: fixture missing', root)
  process.exit(1)
}

console.log('SMOKE Workspace.open(%s)', root)
const ws = Workspace.open(root)
const snap = ws.currentSnapshot
if (!snap?.identity?.state) {
  console.error('SMOKE FAIL: missing identity.state')
  process.exit(1)
}
const nodes = ws.listNodes()
const scopes = ws.listScopes()
if (!Array.isArray(nodes) || nodes.length === 0) {
  console.error('SMOKE FAIL: empty nodes')
  process.exit(1)
}
if (!Array.isArray(scopes) || scopes.length === 0) {
  console.error('SMOKE FAIL: empty scopes')
  process.exit(1)
}
try {
  assert.deepEqual(ws.currentSnapshot, snap)
  assert.ok(ws.findOwner(nodes[0].root))
  assert.ok(ws.explainPath(nodes[0].root))
  assert.ok(ws.health())
  const rebuilt = ws.rebuildSnapshot()
  assert.equal(rebuilt.identity.contentVersion, snap.identity.contentVersion)
  assert.ok(rebuilt.identity.snapshotVersion > snap.identity.snapshotVersion)
  assert.deepEqual(computeDelta(snap, rebuilt), {
    addedNodes: [], removedNodes: [], changedScopes: [], contentChanged: false,
  })
  assert.deepEqual(ws.getAffectedScopes({ stream: 'workspace', kind: 'topologyChanged' }), scopes.map(scope => scope.package))
  assert.throws(() => ws.watchPoll(), /watch not started/)
  assert.throws(() => Workspace.open(root, '{invalid'), /parse error/)
  assert.throws(() => Workspace.open(root, { include: 'not-a-list' }), /parse error/)

  // Parity with the C# binding (m31).
  assert.equal(validateSnapshot(snap).valid, true)
  const scope = ws.explainScope(scopes[0].package)
  assert.deepEqual(scope.included, scopes[0].watch)
  assert.deepEqual(ws.explainScope(scopes[0].root), scope)
  const info = ws.platformInfo()
  assert.equal(typeof info.os, 'string')
  assert.equal(typeof info.caseSensitive, 'boolean')
  const explained = ws.explainPath(join(root, 'node_modules', 'x', 'index.js'))
  assert.equal(explained.ignored, true)
  assert.equal(typeof explained.ignoreRule, 'string')
  assert.equal(typeof explained.ignoreSource, 'string')

  // Affected scopes are node IDs, also when the event names its scope by root path.
  const fileEvent = {
    stream: 'file', kind: 'fileModified', path: join(scopes[0].root, 'x.ts'),
    node: null, scope: scopes[0].root,
  }
  assert.deepEqual(ws.getAffectedScopes(fileEvent), [scopes[0].package])

  // Async variants resolve off the event loop.
  const opened = await Workspace.openAsync(root, { mode: 'workspace' })
  try {
    assert.ok(opened instanceof Workspace)
    assert.equal(opened.currentSnapshot.identity.root, snap.identity.root)
    const rebuiltAsync = await opened.rebuildSnapshotAsync()
    assert.ok(rebuiltAsync.identity.snapshotVersion > opened.currentSnapshot.identity.snapshotVersion - 1)
    await assert.rejects(opened.watchPollAsync(), /watch not started/)
    await assert.rejects(Workspace.openAsync(join(root, 'missing-root')), /./)
  } finally {
    opened.close()
  }
} finally {
  ws.close()
}
console.log('SMOKE OK state=%s nodes=%d scopes=%d', snap.identity.state, nodes.length, scopes.length)
