// The measured fixture and the runner's cleanup, against a real daemon on a
// disposable data directory. Run from the repository root:
// node --test web/performance/measure.test.mjs
import { test } from 'node:test'
import assert from 'node:assert/strict'

import { SIZES, Session, buildBinaries, readEntries, runTurn, alive } from './measure.mjs'

test('the seeded conversations read back whole through GET /entries', { timeout: 900_000 }, async () => {
  await buildBinaries()
  const session = new Session()
  try {
    const seeded = await session.start({ web: false })
    assert.deepEqual(seeded.threads.map((t) => t.size), SIZES)
    for (const { size, id } of seeded.threads) {
      const entries = await readEntries(session.daemon, id)
      assert.equal(entries.length, size, `thread of ${size}`)
      assert.equal(new Set(entries.map((e) => e.id)).size, size, 'unique ids')
      for (let i = 1; i < entries.length; i++) {
        assert.ok(entries[i].ordinal > entries[i - 1].ordinal, 'ascending ordinals')
      }
      for (const entry of entries) {
        assert.match(entry.body, /synthetic/i, 'no real text')
      }
      if (size >= 580) {
        assert.equal(entries.filter((e) => e.kind === 'ToolCall').length, 350, 'the folded run')
      }
      assert.equal(entries.at(-1).kind, 'PermissionAsked', 'a pending permission last')
    }
    for (const prompt of ['perf-burst-100', 'perf-spaced-100']) {
      const appended = await runTurn(session.daemon, seeded.live, prompt)
      assert.equal(appended.filter((e) => e.kind === 'ToolCall').length, 100, prompt)
      assert.equal(new Set(appended.map((e) => e.id)).size, appended.length, 'unique ids')
    }
  } finally {
    await session.stop()
  }
})

test('every child process and page closes even when a case throws', { timeout: 300_000 }, async () => {
  const session = new Session()
  let pids = []
  let pages = []
  await assert.rejects(async () => {
    try {
      await session.start({ web: true })
      pids = session.pids()
      const context = await session.context()
      pages = [await context.newPage(), await context.newPage()]
      throw new Error('a case failed')
    } finally {
      await session.stop()
    }
  }, /a case failed/)
  assert.ok(pids.length >= 2, 'the daemon and the web server ran')
  for (const pid of pids) assert.equal(alive(pid), false, `process ${pid} is gone`)
  for (const page of pages) assert.equal(page.isClosed(), true, 'page closed')
  assert.equal(session.browserConnected(), false, 'browser closed')
})
