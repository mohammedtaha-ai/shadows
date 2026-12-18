// The conversation and multi-tab performance baseline, measured on the real
// product: `shadows serve` on a disposable data directory and free ports,
// seeded by the `seed_performance` example, `fake-acp` as the conversation's
// provider, and the built web served by `vite preview`. Never the person's
// daemon (4318), dev web (5173) or database.
//
// node web/performance/measure.mjs --phase baseline [--reps 5]
import { spawn, execFileSync } from 'node:child_process'
import { createWriteStream, existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { randomUUID } from 'node:crypto'

import { chromium } from 'playwright'

const HERE = dirname(fileURLToPath(import.meta.url))
const ROOT = resolve(HERE, '..', '..')
const EXE = process.platform === 'win32' ? '.exe' : ''
const BIN = {
  shadows: join(ROOT, 'target', 'debug', `shadows${EXE}`),
  fakeAcp: join(ROOT, 'target', 'debug', `fake-acp${EXE}`),
  seed: join(ROOT, 'target', 'debug', 'examples', `seed_performance${EXE}`),
}
const CHROME = 'C:/Program Files/Google/Chrome/Application/chrome.exe'

export const SIZES = [19, 200, 580, 1000, 10000]
/** The web's hidden-page grace (`web/src/stream/thread-stream.ts`). */
export const HIDDEN_GRACE_MS = 30_000
const CASE_TIMEOUT_MS = 60_000
const QUEUE_TIMEOUT_MS = 30_000

// ---------------------------------------------------------------- processes

/** Whether process `pid` still exists. */
export function alive(pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

function run(cmd, args, opts = {}) {
  return new Promise((ok, fail) => {
    const child = spawn(cmd, args, { cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe'], ...opts })
    let out = ''
    let err = ''
    child.stdout.on('data', (d) => (out += d))
    child.stderr.on('data', (d) => (err += d))
    child.on('error', fail)
    child.on('exit', (code) =>
      code === 0 ? ok(out) : fail(new Error(`${cmd} ${args.join(' ')} exited ${code}\n${err.slice(-4000)}`)),
    )
  })
}

/** The seed and fake-acp first, the daemon last: the example builds the
 * binary's crate with test hooks, and the daemon measured must not carry them. */
export async function buildBinaries() {
  await run('cargo', ['build', '-p', 'shadows', '--example', 'seed_performance'])
  await run('cargo', ['build', '-p', 'fake-acp', '--features', 'test-support'])
  await run('cargo', ['build', '-p', 'shadows', '--bin', 'shadows'])
}

function freePort() {
  return new Promise((ok, fail) => {
    const server = createServer()
    server.unref()
    server.on('error', fail)
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address()
      server.close(() => ok(port))
    })
  })
}

async function waitHttp(url, timeoutMs) {
  const end = Date.now() + timeoutMs
  for (;;) {
    try {
      const res = await fetch(url)
      if (res.ok) return
    } catch {
      // Not listening yet.
    }
    if (Date.now() > end) throw new Error(`${url} did not answer in ${timeoutMs} ms`)
    await sleep(250)
  }
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

function withTimeout(promise, ms, what) {
  let timer
  return Promise.race([
    promise,
    new Promise((_, fail) => (timer = setTimeout(() => fail(new Error(`timeout: ${what} after ${ms} ms`)), ms))),
  ]).finally(() => clearTimeout(timer))
}

/** One disposable daemon, web server and browser. `stop` closes all of them,
 * whatever failed before it. */
export class Session {
  #children = []
  #browser = null
  #contexts = []
  dataDir = null
  daemon = null
  web = null
  seeded = null

  async start({ web }) {
    this.dataDir = join(ROOT, 'target', 'tmp', `perf-${Date.now()}-${randomUUID().slice(0, 8)}`)
    const projectDir = join(this.dataDir, 'project')
    mkdirSync(projectDir, { recursive: true })
    const db = join(this.dataDir, 'shadows.sqlite3')
    this.seeded = JSON.parse(await run(BIN.seed, [db, projectDir]))
    const port = await freePort()
    const webPort = await freePort()
    this.daemon = `http://127.0.0.1:${port}`
    this.web = `http://127.0.0.1:${webPort}`
    this.#spawn('daemon', BIN.shadows, [
      'serve', '--db', db, '--bind', `127.0.0.1:${port}`,
      '--harness', BIN.fakeAcp, '--node', BIN.fakeAcp, '--adapter', BIN.fakeAcp,
      '--allow-origin', this.web,
    ])
    await waitHttp(`${this.daemon}/api/projects`, 60_000)
    if (web) {
      const out = join(this.dataDir, 'web')
      const vite = join(ROOT, 'web', 'node_modules', 'vite', 'bin', 'vite.js')
      await run(process.execPath, [vite, 'build', '--outDir', out, '--emptyOutDir', '--logLevel', 'error'], {
        cwd: join(ROOT, 'web'),
        env: { ...process.env, VITE_SHADOWS_URL: this.daemon },
      })
      this.#spawn('web', process.execPath, [
        vite, 'preview', '--outDir', out, '--host', '127.0.0.1', '--port', String(webPort), '--strictPort',
      ], { cwd: join(ROOT, 'web') })
      await waitHttp(this.web, 60_000)
    }
    return this.seeded
  }

  #spawn(name, cmd, args, opts = {}) {
    const log = createWriteStream(join(this.dataDir, `${name}.log`))
    const child = spawn(cmd, args, { cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe'], ...opts })
    child.stdout.pipe(log)
    child.stderr.pipe(log)
    this.#children.push(child)
  }

  pids() {
    return this.#children.map((c) => c.pid)
  }

  async browser() {
    if (!this.#browser) {
      this.#browser = await chromium.launch({
        headless: true,
        ...(existsSync(CHROME) ? { executablePath: CHROME } : {}),
      })
    }
    return this.#browser
  }

  browserConnected() {
    return this.#browser?.isConnected() ?? false
  }

  /** A fresh context: no cache, cookies or connections shared with another case. */
  async context() {
    const context = await (await this.browser()).newContext({ viewport: { width: 1280, height: 900 } })
    await context.addInitScript(INIT)
    this.#contexts.push(context)
    return context
  }

  async closeContexts() {
    const contexts = this.#contexts.splice(0)
    for (const context of contexts) await context.close().catch(() => {})
  }

  async stop() {
    await this.closeContexts()
    if (this.#browser) await this.#browser.close().catch(() => {})
    for (const child of this.#children.splice(0)) {
      if (child.exitCode === null && child.signalCode === null) {
        const exited = new Promise((r) => child.once('exit', r))
        if (process.platform === 'win32') {
          try {
            execFileSync('taskkill', ['/pid', String(child.pid), '/T', '/F'], { stdio: 'ignore' })
          } catch {
            child.kill('SIGKILL')
          }
        } else {
          child.kill('SIGKILL')
        }
        await withTimeout(exited, 10_000, 'process exit').catch(() => {})
      }
    }
    if (this.dataDir && !process.env.PERF_KEEP) {
      // SQLite's files can stay locked for a moment after the daemon exits.
      for (let i = 0; i < 10; i++) {
        try {
          rmSync(this.dataDir, { recursive: true, force: true })
          break
        } catch {
          await sleep(500)
        }
      }
    }
  }
}

// ---------------------------------------------------------------- the API

export async function readEntries(daemon, thread) {
  const res = await fetch(`${daemon}/api/threads/${thread}/entries`)
  if (!res.ok) throw new Error(`GET entries ${res.status}`)
  return res.json()
}

/** Starts `prompt` as a turn on `thread`, waits for it to end, and answers the
 * entries it appended. */
export async function runTurn(daemon, thread, prompt, onStarted = () => {}) {
  const before = await readEntries(daemon, thread)
  const res = await fetch(`${daemon}/api/threads/${thread}/turns`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ command_id: randomUUID(), prompt, model: 'fake-large', mode: 'auto', effort: 'high' }),
  })
  if (res.status !== 202) throw new Error(`POST turns ${res.status}: ${await res.text()}`)
  const { operation_id } = await res.json()
  onStarted()
  const end = Date.now() + CASE_TIMEOUT_MS
  for (;;) {
    const ops = await (await fetch(`${daemon}/api/threads/${thread}/operations`)).json()
    const op = ops.find((o) => o.id === operation_id)
    if (op?.finished_at) {
      if (op.failure_reason) throw new Error(`turn failed: ${op.failure_reason}`)
      break
    }
    if (Date.now() > end) throw new Error(`timeout: turn ${prompt}`)
    await sleep(100)
  }
  const after = await readEntries(daemon, thread)
  const known = new Set(before.map((e) => e.id))
  return after.filter((e) => !known.has(e.id))
}

// ---------------------------------------------------------------- the browser

/** Installed before any page script: the first visible entry and long tasks. */
const INIT = `
  window.__perf = { firstEntry: null, longTasks: [] };
  new PerformanceObserver((list) => {
    for (const e of list.getEntries()) window.__perf.longTasks.push(e.duration);
  }).observe({ type: 'longtask', buffered: true });
  const watch = () => {
    const seen = () => {
      if (window.__perf.firstEntry !== null) return;
      const el = document.querySelector('[data-entry-kind]');
      if (el && el.getBoundingClientRect().height > 0) window.__perf.firstEntry = performance.now();
    };
    new MutationObserver(seen).observe(document, { childList: true, subtree: true });
    seen();
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', watch); else watch();
`

function routeOf(url) {
  const { pathname } = new URL(url)
  return pathname
    .split('/')
    .map((s) => (/^[0-9a-f-]{20,}$/i.test(s) || (s.length >= 16 && /\d/.test(s)) ? '{id}' : s))
    .join('/')
}

/** The daemon's requests one page made, read from Chrome's own network log. */
class NetLog {
  #requests = new Map()
  constructor(cdp, origin) {
    this.cdp = cdp
    cdp.on('Network.requestWillBeSent', (e) => {
      if (!e.request.url.startsWith(origin)) return
      this.#requests.set(e.requestId, {
        url: e.request.url, method: e.request.method, route: `${e.request.method} ${routeOf(e.request.url)}`,
        sentAt: e.timestamp, queueMs: null, bytes: 0, done: false, stream: false,
      })
    })
    cdp.on('Network.responseReceived', (e) => {
      const r = this.#requests.get(e.requestId)
      if (!r) return
      r.stream = e.response.mimeType === 'text/event-stream'
      const t = e.response.timing
      if (t) r.queueMs = (t.requestTime + t.sendStart / 1000 - r.sentAt) * 1000
    })
    cdp.on('Network.dataReceived', (e) => {
      const r = this.#requests.get(e.requestId)
      if (r && !r.done) r.bytes += e.encodedDataLength
    })
    cdp.on('Network.loadingFinished', (e) => {
      const r = this.#requests.get(e.requestId)
      if (r) Object.assign(r, { bytes: Math.max(r.bytes, e.encodedDataLength), done: true })
    })
    cdp.on('Network.loadingFailed', (e) => {
      const r = this.#requests.get(e.requestId)
      if (r) r.done = true
    })
  }

  static async attach(context, page, origin) {
    const cdp = await context.newCDPSession(page)
    await cdp.send('Network.enable')
    await cdp.send('Performance.enable')
    return new NetLog(cdp, origin)
  }

  reset() {
    this.#requests.clear()
  }

  busy() {
    return [...this.#requests.values()].some((r) => !r.done && !r.stream)
  }

  /** Requests and bytes per route, SSE streams included. */
  byRoute() {
    const out = {}
    for (const r of this.#requests.values()) {
      if (r.method === 'OPTIONS') continue
      const row = (out[r.route] ??= { requests: 0, bytes: 0 })
      row.requests++
      row.bytes += r.bytes
    }
    return out
  }

  totalBytes() {
    return [...this.#requests.values()].reduce((n, r) => n + r.bytes, 0)
  }

  last(url) {
    return [...this.#requests.values()].filter((r) => r.url === url).at(-1)
  }

  /** Until no non-stream request has been in flight for `quietMs`. */
  async settle(quietMs = 1500, timeoutMs = CASE_TIMEOUT_MS) {
    const end = Date.now() + timeoutMs
    let quietSince = Date.now()
    for (;;) {
      if (this.busy()) quietSince = Date.now()
      if (Date.now() - quietSince >= quietMs) return
      if (Date.now() > end) throw new Error('timeout: the page never settled')
      await sleep(100)
    }
  }

  async heap() {
    await this.cdp.send('HeapProfiler.collectGarbage').catch(() => {})
    const { metrics } = await this.cdp.send('Performance.getMetrics')
    return metrics.find((m) => m.name === 'JSHeapUsedSize')?.value ?? null
  }
}

async function pageState(page) {
  return page.evaluate(() => ({
    firstEntry: window.__perf.firstEntry,
    longTasks: window.__perf.longTasks.length,
    longTaskMs: window.__perf.longTasks.reduce((a, b) => a + b, 0),
    rows: document.querySelectorAll('[data-entry-kind]').length,
    visibility: document.visibilityState,
  }))
}

// ---------------------------------------------------------------- the cases

function threadUrl(s, thread) {
  return `${s.web}/projects/${s.seeded.project}/threads/${thread}`
}

async function openThread(s, context, thread, { empty = false } = {}) {
  const page = await context.newPage()
  const net = await NetLog.attach(context, page, s.daemon)
  await page.goto(threadUrl(s, thread))
  // The live thread starts empty: it has no entry to wait for, only its composer.
  if (empty) await page.waitForSelector('textarea', { state: 'visible', timeout: CASE_TIMEOUT_MS })
  else await page.waitForSelector('[data-entry-kind]', { state: 'visible', timeout: CASE_TIMEOUT_MS })
  return { page, net }
}

/** One conversation opened cold: first visible entry, bytes and requests per
 * route, long tasks, DOM rows and heap once settled. */
async function historyCase(s, { size, id }) {
  const context = await s.context()
  const { page, net } = await openThread(s, context, id)
  await net.settle()
  const state = await pageState(page)
  return {
    size,
    firstEntryMs: state.firstEntry,
    longTasks: state.longTasks,
    longTaskMs: state.longTaskMs,
    domRows: state.rows,
    heapBytes: await net.heap(),
    bytes: net.totalBytes(),
    routes: net.byRoute(),
  }
}

/** How long `page`'s GET /api/projects waits in Chrome's queue before it is sent. */
async function projectsQueue(s, page, net) {
  const url = `${s.daemon}/api/projects`
  const totalMs = await withTimeout(
    page.evaluate(async (u) => {
      const t = performance.now()
      await (await fetch(u, { cache: 'no-store' })).text()
      return performance.now() - t
    }, url),
    QUEUE_TIMEOUT_MS,
    'GET /api/projects',
  )
  return { queueMs: net.last(url)?.queueMs ?? null, totalMs }
}

async function windowsCase(s, n) {
  const context = await s.context()
  const thread = s.seeded.threads[0].id
  const pages = []
  for (let i = 0; i < n; i++) pages.push(await openThread(s, context, thread))
  await pages[0].net.settle()
  return projectsQueue(s, pages[0].page, pages[0].net)
}

async function tabsBurstCase(s) {
  const context = await s.context()
  const thread = s.seeded.threads[0].id
  const opened = []
  const started = Date.now()
  for (let i = 0; i < 10; i++) {
    const page = await context.newPage()
    const net = await NetLog.attach(context, page, s.daemon)
    opened.push({ page, net, load: page.goto(threadUrl(s, thread)).catch((e) => e) })
    await sleep(150)
  }
  const openedMs = Date.now() - started
  const last = opened.at(-1)
  await withTimeout(last.load, CASE_TIMEOUT_MS, 'the tenth tab loads')
  return { openedMs, ...(await projectsQueue(s, last.page, last.net)) }
}

async function hiddenCase(s) {
  const context = await s.context()
  const thread = s.seeded.threads[0].id
  const pages = []
  for (let i = 0; i < 6; i++) pages.push(await openThread(s, context, thread))
  for (const { page } of pages.slice(1)) {
    const cdp = await context.newCDPSession(page)
    const { windowId } = await cdp.send('Browser.getWindowForTarget')
    await cdp.send('Browser.setWindowBounds', { windowId, bounds: { windowState: 'minimized' } })
  }
  const hidden = []
  for (const { page } of pages.slice(1)) hidden.push((await pageState(page)).visibility)
  if (!hidden.every((v) => v === 'hidden')) throw new Error(`tabs not hidden: ${hidden.join(',')}`)
  await sleep(HIDDEN_GRACE_MS + 5_000)
  return projectsQueue(s, pages[0].page, pages[0].net)
}

async function liveCase(s, prompt) {
  const context = await s.context()
  const { page, net } = await openThread(s, context, s.seeded.live, { empty: true })
  await net.settle()
  const before = await pageState(page)
  net.reset()
  const started = Date.now()
  const appended = await runTurn(s.daemon, s.seeded.live, prompt)
  const tools = appended.filter((e) => e.kind === 'ToolCall').length
  if (tools !== 100) throw new Error(`${prompt} appended ${tools} tool calls, not 100`)
  await net.settle()
  const after = await pageState(page)
  return {
    turnMs: Date.now() - started,
    appended: appended.length,
    bytes: net.totalBytes(),
    routes: net.byRoute(),
    longTasks: after.longTasks - before.longTasks,
    longTaskMs: after.longTaskMs - before.longTaskMs,
    domRows: after.rows,
  }
}

// ---------------------------------------------------------------- the matrix

function stats(values) {
  const v = values.filter((x) => typeof x === 'number').sort((a, b) => a - b)
  if (!v.length) return null
  const mid = Math.floor(v.length / 2)
  return { median: v.length % 2 ? v[mid] : (v[mid - 1] + v[mid]) / 2, worst: v.at(-1) }
}

async function repeat(s, name, reps, fn) {
  const runs = []
  for (let i = 0; i < reps; i++) {
    try {
      runs.push({ ok: true, ...(await withTimeout(fn(), 4 * CASE_TIMEOUT_MS + HIDDEN_GRACE_MS, name)) })
    } catch (e) {
      runs.push({ ok: false, error: String(e.message ?? e) })
    } finally {
      await s.closeContexts()
    }
    process.stderr.write(`${name} ${i + 1}/${reps}: ${runs.at(-1).ok ? 'ok' : runs.at(-1).error}\n`)
  }
  const ok = runs.filter((r) => r.ok)
  const keys = new Set(ok.flatMap((r) => Object.keys(r).filter((k) => typeof r[k] === 'number')))
  const summary = Object.fromEntries([...keys].map((k) => [k, stats(ok.map((r) => r[k]))]))
  return { name, failures: runs.length - ok.length, summary, runs }
}

function table(results) {
  const lines = ['| Case | Failures | Metric | Median | Worst |', '|---|---|---|---|---|']
  for (const r of results) {
    const metrics = Object.entries(r.summary)
    if (!metrics.length) lines.push(`| ${r.name} | ${r.failures} | — | — | — |`)
    for (const [k, v] of metrics) {
      if (k === 'size') continue
      lines.push(`| ${r.name} | ${r.failures} | ${k} | ${round(v.median)} | ${round(v.worst)} |`)
    }
  }
  return lines.join('\n')
}

const round = (x) => (Math.abs(x) >= 100 ? Math.round(x) : Math.round(x * 10) / 10)

async function main() {
  const args = process.argv.slice(2)
  const phase = args[args.indexOf('--phase') + 1]
  if (!args.includes('--phase') || !phase) throw new Error('usage: measure.mjs --phase <name> [--reps 5]')
  const reps = args.includes('--reps') ? Number(args[args.indexOf('--reps') + 1]) : 5
  const sha = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: ROOT }).toString().trim()
  await buildBinaries()
  const s = new Session()
  const results = []
  let browserVersion = null
  try {
    await s.start({ web: true })
    browserVersion = (await s.browser()).version()
    for (const thread of s.seeded.threads) {
      results.push(await repeat(s, `history ${thread.size}`, reps, () => historyCase(s, thread)))
    }
    for (const n of [1, 4, 6]) {
      results.push(await repeat(s, `projects GET, ${n} visible`, reps, () => windowsCase(s, n)))
    }
    results.push(await repeat(s, 'projects GET, 10 tabs in 2 s', reps, () => tabsBurstCase(s)))
    results.push(await repeat(s, 'projects GET, 5 hidden after grace', reps, () => hiddenCase(s)))
    results.push(await repeat(s, 'live turn, burst of 100', reps, () => liveCase(s, 'perf-burst-100')))
    results.push(await repeat(s, 'live turn, 100 spaced', reps, () => liveCase(s, 'perf-spaced-100')))
  } finally {
    await s.stop()
  }
  const out = join(HERE, 'results')
  mkdirSync(out, { recursive: true })
  const stamp = new Date().toISOString().replace(/[:.]/g, '-')
  const record = { phase, sha, reps, browserVersion, platform: process.platform, at: new Date().toISOString(), results }
  writeFileSync(join(out, `${phase}-${stamp}.json`), JSON.stringify(record, null, 2))
  const md = `# ${phase} at ${sha}\n\nBrowser ${browserVersion}, ${reps} repetitions.\n\n${table(results)}\n`
  writeFileSync(join(out, `${phase}-${stamp}.md`), md)
  process.stdout.write(md)
  const incomplete = results.filter((r) => r.runs.length !== reps)
  if (incomplete.length) throw new Error(`incomplete: ${incomplete.map((r) => r.name).join(', ')}`)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(e)
    process.exitCode = 1
  })
}
