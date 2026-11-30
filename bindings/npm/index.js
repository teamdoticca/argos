'use strict'

const native = require('./binding.js')

const { Workspace, computeDelta, validateSnapshot } = native

function delay(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms))
}

/**
 * Async iterator over watch events. Each poll runs on the libuv thread pool, so the
 * event loop stays free. Abort via AbortSignal; the watch stops when iteration ends.
 * @param {InstanceType<typeof Workspace>} workspace
 * @param {AbortSignal} [signal]
 * @param {number} [intervalMs]
 */
async function* watch(workspace, signal, intervalMs = 50) {
  workspace.watchStart()
  try {
    while (!signal?.aborted) {
      const events = await workspace.watchPollAsync()
      for (const ev of events) {
        yield ev
      }
      await delay(intervalMs)
    }
  } finally {
    workspace.watchStop()
  }
}

module.exports = {
  Workspace,
  computeDelta,
  validateSnapshot,
  watch,
}
