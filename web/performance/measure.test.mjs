// The measured fixture and the runner's cleanup, against a real daemon on a
// disposable data directory. Run from the repository root:
// node --test web/performance/measure.test.mjs
import { test } from 'node:test'
import assert from 'node:assert/strict'

import { SIZES, Session, buildBinaries, readEntries, runTurn, alive, compare, acceptanceOf, REQUIRED } from './measure.mjs'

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

// ---- the comparison: pure, no daemon

const sample = (name, summary = {}) => ({ name, failures: 0, runs: [{ ok: true }], summary })
const metric = (median, worst = median) => ({ median, worst })
const good = { missingDurables: 0, duplicateEntries: 0, openAfterCleanup: 0, anchorDriftPx: 0, fullEntryReadsAfterMount: 0, ssePerBrowser: 1, probeTimeouts: 0, probeP95Ms: 40 }
const base = () => ({ browserVersion: '158.0.1', results: [sample('history 580', { firstEntryMs: metric(500), heapBytes: metric(1000) })] })
const cand = (extra = {}) => ({ browserVersion: '158.0.9', acceptance: { ...good }, results: [sample('history 580', { firstEntryMs: metric(400), heapBytes: metric(1000) })], ...extra })

test('accepts a candidate that holds every required outcome', () => {
  assert.deepEqual(compare(base(), cand()), { passed: true, failures: [], regressions: [] })
})

test('fails on dropped durable events, timeout and anchor drift', () => {
  for (const [name, value] of [['missingDurables', 1], ['duplicateEntries', 2], ['openAfterCleanup', 1], ['anchorDriftPx', 3],
    ['fullEntryReadsAfterMount', 1], ['ssePerBrowser', 6], ['probeTimeouts', 1], ['probeP95Ms', 1500]]) {
    const answer = compare(base(), cand({ acceptance: { ...good, [name]: value } }))
    assert.equal(answer.passed, false, name)
    assert.ok(answer.failures.some((f) => f.startsWith(name)), name)
  }
  assert.deepEqual(Object.keys(REQUIRED).sort(), Object.keys(good).sort())
})

test('a scenario or a figure that is not there is missing, never zero', () => {
  const lost = compare(base(), cand({ results: [] }))
  assert.equal(lost.passed, false)
  assert.ok(lost.failures.includes('missing scenario: history 580'))
  const unmeasured = compare(base(), cand({ acceptance: { ...good, missingDurables: undefined } }))
  assert.ok(unmeasured.failures.includes('missing: missingDurables'))
  assert.equal(compare(base(), cand({ acceptance: undefined })).passed, false)
})

test('a scenario whose runs failed refuses the candidate', () => {
  const failed = { ...sample('history 580'), failures: 2, runs: [{ ok: false }, { ok: false }, { ok: true }] }
  const answer = compare(base(), cand({ results: [failed] }))
  assert.ok(answer.failures.includes('failed: history 580 (2 of 3 runs)'))
})

test('refuses another fixture seed, viewport, build mode or browser major', () => {
  for (const fixture of [{ seed: 'other' }, { viewport: '1030x901' }, { buildMode: 'release' }]) {
    const answer = compare(base(), cand({ fixture }))
    assert.equal(answer.passed, false)
    assert.match(answer.failures[0], /not comparable/)
  }
  const answer = compare(base(), cand({ browserVersion: '160.0.1' }))
  assert.match(answer.failures[0], /browser/)
})

test('lists a figure more than 10 percent slower without refusing for it', () => {
  const slower = cand({ results: [sample('history 580', { firstEntryMs: metric(600), heapBytes: metric(1000) })] })
  const answer = compare(base(), slower)
  assert.equal(answer.passed, true)
  assert.deepEqual(answer.regressions, ['history 580 firstEntryMs: 500 to 600'])
})

test('the acceptance figures are the worst over the cases that carry them', () => {
  const results = [
    sample('live turn, burst of 100', { missingDurables: metric(0, 2), duplicateEntries: metric(0, 0) }),
    sample('projects GET, 6 visible', { streamRequests: metric(1, 1), probeTimeouts: metric(0, 0), probeP95Ms: metric(30, 80) }),
    sample('anchor 580', { anchorDriftPx: metric(0, 1) }),
  ]
  const figures = acceptanceOf(results, 0)
  assert.equal(figures.missingDurables, 2)
  assert.equal(figures.ssePerBrowser, 1)
  assert.equal(figures.probeP95Ms, 80)
  assert.equal(figures.anchorDriftPx, 1)
  assert.equal(figures.fullEntryReadsAfterMount, undefined)
})
