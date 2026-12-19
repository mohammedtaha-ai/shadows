// The conversation and multi-tab performance baseline, measured on the real
// product: `shadows serve` on a disposable data directory and free ports,
// seeded by the `seed_performance` example, `fake-acp` as the conversation's
// provider, and the built web served by `vite preview`. Never the person's
// daemon (4318), dev web (5173) or database.
//
// node web/performance/measure.mjs --phase baseline [--reps 5]
// node web/performance/measure.mjs --phase candidate --baseline <results/baseline-….json>
//
// PERF_BIN_DIR names a folder holding copies of shadows, fake-acp and seed_performance; the
// binaries are then not built, and a running daemon of the person's own cannot block the link.
import { spawn, execFileSync } from 'node:child_process'
import http from 'node:http'
import { createWriteStream, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { randomUUID } from 'node:crypto'

import { chromium } from 'playwright'

const HERE = dirname(fileURLToPath(import.meta.url))
const ROOT = resolve(HERE, '..', '..')
const EXE = process.platform === 'win32' ? '.exe' : ''
const COPIES = process.env.PERF_BIN_DIR
const BIN = {
  shadows: join(COPIES ?? join(ROOT, 'target', 'debug'), `shadows${EXE}`),
  fakeAcp: join(COPIES ?? join(ROOT, 'target', 'debug'), `fake-acp${EXE}`),
  seed: join(COPIES ?? join(ROOT, 'target', 'debug', 'examples'), `seed_performance${EXE}`),
}
const CHROME = 'C:/Program Files/Google/Chrome/Application/chrome.exe'

export const SIZES = [19, 200, 580, 1000, 10000]
/** The web's hidden-page grace (`web/src/stream/thread-stream.ts`). */
export const HIDDEN_GRACE_MS = 5_000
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
  if (COPIES) return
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

/** A pass-through in front of the daemon that counts the event connection. The worker that
 * shares one connection among the tabs makes its requests outside any page's network log, so
 * the count is taken where every request arrives. */
export class CountingProxy {
  streams = 0
  open = 0
  maxOpen = 0
  controls = 0
  #server = null

  /** Forgets what was counted; the connections open now stay counted as open. */
  reset() {
    this.streams = 0
    this.controls = 0
    this.maxOpen = this.open
  }

  snapshot() {
    return { streams: this.streams, open: this.open, maxOpen: this.maxOpen, controls: this.controls }
  }

  listen(upstreamPort) {
    this.#server = http.createServer((req, res) => {
      const path = (req.url ?? '').split('?')[0]
      const stream = req.method === 'GET' && path === '/api/streams'
      if (stream) {
        this.streams++
        this.open++
        this.maxOpen = Math.max(this.maxOpen, this.open)
      }
      if (req.method === 'PUT' && path === '/api/streams/subscriptions') this.controls++
      const up = http.request(
        { host: '127.0.0.1', port: upstreamPort, path: req.url, method: req.method, headers: { ...req.headers, host: `127.0.0.1:${upstreamPort}` } },
        (answer) => {
          res.writeHead(answer.statusCode ?? 502, answer.headers)
          answer.pipe(res)
        },
      )
      up.on('error', () => res.destroy())
      let closed = false
      res.on('close', () => {
        up.destroy()
        if (stream && !closed) { closed = true; this.open-- }
      })
      req.pipe(up)
    })
    return new Promise((ok, fail) => {
      this.#server.on('error', fail)
      this.#server.listen(0, '127.0.0.1', () => ok(this.#server.address().port))
    })
  }

  close() {
    this.#server?.closeAllConnections?.()
    return new Promise((ok) => (this.#server ? this.#server.close(() => ok()) : ok()))
  }
}

/** One disposable daemon, web server and browser. `stop` closes all of them,
 * whatever failed before it. */
export class Session {
  #children = []
  #browser = null
  #contexts = []
  dataDir = null
  /** The address pages and probes use: the counting proxy in front of the daemon. */
  daemon = null
  upstream = null
  web = null
  seeded = null
  proxy = new CountingProxy()
  #daemonArgs = null

  async start({ web }) {
    this.dataDir = join(ROOT, 'target', 'tmp', `perf-${Date.now()}-${randomUUID().slice(0, 8)}`)
    const projectDir = join(this.dataDir, 'project')
    mkdirSync(projectDir, { recursive: true })
    const db = join(this.dataDir, 'shadows.sqlite3')
    this.seeded = JSON.parse(await run(BIN.seed, [db, projectDir]))
    const port = await freePort()
    const webPort = await freePort()
    this.upstream = `http://127.0.0.1:${port}`
    this.web = `http://127.0.0.1:${webPort}`
    this.daemon = `http://127.0.0.1:${await this.proxy.listen(port)}`
    this.#daemonArgs = [
      'serve', '--db', db, '--bind', `127.0.0.1:${port}`,
      '--harness', BIN.fakeAcp, '--node', BIN.fakeAcp, '--adapter', BIN.fakeAcp,
      '--allow-origin', this.web,
    ]
    this.#spawn('daemon', BIN.shadows, this.#daemonArgs)
    await waitHttp(`${this.upstream}/api/projects`, 60_000)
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

  #spawn(name, cmd, args, { append = false, ...opts } = {}) {
    const log = createWriteStream(join(this.dataDir, `${name}.log`), { flags: append ? 'a' : 'w' })
    const child = spawn(cmd, args, { cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe'], ...opts })
    child.stdout.pipe(log)
    child.stderr.pipe(log)
    this.#children.push(child)
  }

  /** Stops the daemon and starts it again on the same database and port. */
  async restartDaemon() {
    const [daemon] = this.#children
    await new Promise((ok) => {
      daemon.once('exit', ok)
      if (process.platform === 'win32') {
        try { execFileSync('taskkill', ['/pid', String(daemon.pid), '/T', '/F'], { stdio: 'ignore' }) } catch { daemon.kill('SIGKILL') }
      } else daemon.kill('SIGKILL')
    })
    this.#children.shift()
    this.#spawn('daemon', BIN.shadows, this.#daemonArgs, { append: true })
    this.#children.unshift(this.#children.pop())
    await waitHttp(`${this.upstream}/api/projects`, 60_000)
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
    await this.proxy.close()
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

export const PROBES = 30

/** The first probe as the baseline took it, then the rest of ${PROBES}: the 95th percentile of their
 * total times, and how many did not answer in time. */
async function probed(s, page, net) {
  const first = await projectsQueue(s, page, net)
  const totals = [first.totalMs]
  let timeouts = 0
  for (let i = 1; i < PROBES; i++) {
    try {
      totals.push((await projectsQueue(s, page, net)).totalMs)
    } catch {
      timeouts++
    }
  }
  totals.sort((x, y) => x - y)
  return { ...first, probeP95Ms: totals[Math.max(0, Math.ceil(totals.length * 0.95) - 1)], probeTimeouts: timeouts }
}

/** What the counting proxy saw since `reset`, as case metrics. */
const streamsSeen = (s) => {
  const { streams, maxOpen, open, controls } = s.proxy.snapshot()
  return { streamRequests: streams, maxOpenStreams: maxOpen, openStreams: open, controlPuts: controls }
}

function exactlyOne(name, seen) {
  if (seen.streamRequests !== 1) throw new Error(`${name}: ${seen.streamRequests} GET /api/streams requests across all tabs, not 1`)
}

async function windowsCase(s, n) {
  const context = await s.context()
  const thread = s.seeded.threads[0].id
  s.proxy.reset()
  const pages = []
  for (let i = 0; i < n; i++) pages.push(await openThread(s, context, thread))
  await pages[0].net.settle()
  const probe = await probed(s, pages[0].page, pages[0].net)
  const seen = streamsSeen(s)
  if (n >= 6) exactlyOne(`${n} windows`, seen)
  return { ...probe, ...seen }
}

async function tabsBurstCase(s) {
  const context = await s.context()
  const thread = s.seeded.threads[0].id
  s.proxy.reset()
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
  const probe = await probed(s, last.page, last.net)
  const seen = streamsSeen(s)
  exactlyOne('10 tabs', seen)
  return { openedMs, ...probe, ...seen }
}

/** A page's own visibility handling, driven the way the browser drives it. Headless Chrome keeps a
 * minimized window visible, so `hidden` is set on the page and `visibilitychange` dispatched. */
function hidePage(page) {
  return page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' })
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => true })
    document.dispatchEvent(new Event('visibilitychange'))
  })
}

async function hiddenCase(s) {
  const context = await s.context()
  const thread = s.seeded.threads[0].id
  s.proxy.reset()
  const pages = []
  for (let i = 0; i < 6; i++) pages.push(await openThread(s, context, thread))
  for (const { page } of pages.slice(1)) await hidePage(page)
  const hidden = []
  for (const { page } of pages.slice(1)) hidden.push((await pageState(page)).visibility)
  if (!hidden.every((v) => v === 'hidden')) throw new Error(`tabs not hidden: ${hidden.join(',')}`)
  await sleep(HIDDEN_GRACE_MS + 5_000)
  const probe = await probed(s, pages[0].page, pages[0].net)
  const seen = streamsSeen(s)
  // One visible tab still holds the one connection; the five hidden ones have released their keys.
  if (seen.openStreams !== 1) throw new Error(`${seen.openStreams} event connections open after the grace, not 1`)
  return { ...probe, ...seen }
}

/** An older conversation read from its end upward: the first visible entry's place in the view the
 * moment the reader reaches the top, and again once the page above has arrived. */
async function anchorCase(s, { size, id }) {
  const context = await s.context()
  const { page, net } = await openThread(s, context, id)
  await net.settle()
  net.reset()
  // Scrolled to near the top in one step, the row then at the top of the view is noted once its
  // rows are drawn, as close to the scroll event that asks for the page above as a page can be read.
  const before = await page.evaluate(async () => {
    const scroller = document.querySelector('li[data-index]').closest('.overflow-y-auto')
    scroller.scrollTop = 120
    // The rows for this place are mounted two frames on.
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
    const top = scroller.getBoundingClientRect().top
    const row = [...scroller.querySelectorAll('li[data-index]')].find((el) => el.getBoundingClientRect().bottom > top + 1)
    // A row is told by the number in its seeded heading: its key is not in the page, and its text
    // changes once its markdown is drawn.
    return row ? { text: /heading (\d+)/.exec(row.textContent)?.[0] ?? null, offset: row.getBoundingClientRect().top - top } : null
  })
  if (before === null || before.text === null) throw new Error('no seeded entry was visible')
  await net.settle(1000)
  await sleep(500)
  const after = await page.evaluate((text) => {
    const scroller = document.querySelector('li[data-index]').closest('.overflow-y-auto')
    const el = [...scroller.querySelectorAll('li[data-index]')].find((li) => li.textContent.includes(text))
    return el ? el.getBoundingClientRect().top - scroller.getBoundingClientRect().top : null
  }, before.text)
  const older = Object.entries(net.byRoute()).filter(([route]) => route.includes('/entries/page')).reduce((n, [, row]) => n + row.requests, 0)
  return { size, olderPageReads: older, anchorDriftPx: after === null ? Infinity : Math.abs(after - before.offset) }
}

/** The daemon restarted under open tabs: they reconnect, once each, without a loop. */
async function recoveryCase(s) {
  const context = await s.context()
  const thread = s.seeded.threads[0].id
  const pages = []
  for (let i = 0; i < 3; i++) pages.push(await openThread(s, context, thread))
  await pages[0].net.settle()
  s.proxy.reset()
  await s.restartDaemon()
  await sleep(15_000)
  const seen = streamsSeen(s)
  if (seen.openStreams !== 1) throw new Error(`${seen.openStreams} event connections open after the restart, not 1`)
  if (seen.streamRequests > 5) throw new Error(`${seen.streamRequests} reconnects in 15 s: a loop`)
  const probe = await projectsQueue(s, pages[0].page, pages[0].net)
  return { ...probe, ...seen }
}

/** Closes every page and counts what stays open at the daemon. */
async function leftOpen(s) {
  await s.closeContexts()
  await sleep(2_000)
  return s.proxy.snapshot().open
}

async function liveCase(s, prompt) {
  const context = await s.context()
  const { page, net } = await openThread(s, context, s.seeded.live, { empty: true })
  await net.settle()
  const before = await pageState(page)
  net.reset()
  // Every entry the page was sent while the turn ran, by ordinal.
  const received = []
  const read = []
  page.on('response', (res) => {
    if (!res.url().includes('/entries/page')) return
    read.push(res.json().then((body) => { for (const entry of body.items) received.push(entry.ordinal) }).catch(() => {}))
  })
  const started = Date.now()
  const appended = await runTurn(s.daemon, s.seeded.live, prompt)
  const tools = appended.filter((e) => e.kind === 'ToolCall').length
  if (tools !== 100) throw new Error(`${prompt} appended ${tools} tool calls, not 100`)
  await net.settle()
  await Promise.all(read)
  const after = await pageState(page)
  const got = new Set(received)
  const routes = net.byRoute()
  return {
    turnMs: Date.now() - started,
    appended: appended.length,
    bytes: net.totalBytes(),
    routes,
    missingDurables: appended.filter((entry) => !got.has(entry.ordinal)).length,
    duplicateEntries: received.length - got.size,
    fullEntryReadsAfterMount: routes['GET /api/threads/{id}/entries']?.requests ?? 0,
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

// ---------------------------------------------------------------- the comparison

/** What a baseline taken before the fixture was recorded is read as. */
export const FIXTURE = { seed: 'perf-v1', viewport: '1280x900', buildMode: 'debug' }

/** What a candidate must show, whatever the speed. */
export const REQUIRED = {
  missingDurables: (v) => v === 0,
  duplicateEntries: (v) => v === 0,
  openAfterCleanup: (v) => v === 0,
  anchorDriftPx: (v) => v <= 2,
  fullEntryReadsAfterMount: (v) => v === 0,
  ssePerBrowser: (v) => v === 1,
  probeTimeouts: (v) => v === 0,
  probeP95Ms: (v) => v < 1000,
}

const SLOWER = ['firstEntryMs', 'longTaskMs', 'heapBytes', 'bytes']
const major = (version) => String(version).split('.')[0]

/** Whether `candidate` may be accepted against `baseline`: the same fixture, every baseline
 * scenario present and passing, and every required outcome met. A scenario or a figure that is
 * not there is named as missing, never read as zero. Slower figures are listed, not failed. */
export function compare(baseline, candidate) {
  const failures = []
  const regressions = []
  const b = { ...FIXTURE, ...(baseline.fixture ?? {}) }
  const c = { ...FIXTURE, ...(candidate.fixture ?? {}) }
  for (const key of Object.keys(FIXTURE)) {
    if (b[key] !== c[key]) failures.push(`not comparable: ${key} is ${b[key]} in the baseline and ${c[key]} in the candidate`)
  }
  if (major(baseline.browserVersion) !== major(candidate.browserVersion)) {
    failures.push(`not comparable: browser ${baseline.browserVersion} in the baseline, ${candidate.browserVersion} in the candidate`)
  }
  if (failures.length) return { passed: false, failures, regressions }
  const now = new Map(candidate.results.map((r) => [r.name, r]))
  for (const base of baseline.results) {
    const found = now.get(base.name)
    if (found === undefined) { failures.push(`missing scenario: ${base.name}`); continue }
    if (found.runs.length === 0) failures.push(`missing runs: ${base.name}`)
    if (found.failures > 0) failures.push(`failed: ${base.name} (${found.failures} of ${found.runs.length} runs)`)
    for (const metric of SLOWER) {
      const was = base.summary[metric]?.median
      const is = found.summary[metric]?.median
      if (typeof was === 'number' && typeof is === 'number' && was > 0 && is > was * 1.1) {
        regressions.push(`${base.name} ${metric}: ${Math.round(was)} to ${Math.round(is)}`)
      }
    }
  }
  for (const result of candidate.results) {
    if (!baseline.results.some((r) => r.name === result.name) && result.failures > 0) {
      failures.push(`failed: ${result.name} (${result.failures} of ${result.runs.length} runs)`)
    }
  }
  for (const [name, holds] of Object.entries(REQUIRED)) {
    const value = candidate.acceptance?.[name]
    if (typeof value !== 'number') failures.push(`missing: ${name}`)
    else if (!holds(value)) failures.push(`${name} is ${value}`)
  }
  return { passed: failures.length === 0, failures, regressions }
}

/** The worst of a figure over the cases that carry it; undefined when none does. */
function worst(results, metric, only = () => true) {
  const values = results.filter(only).map((r) => r.summary[metric]?.worst).filter((v) => typeof v === 'number')
  return values.length ? Math.max(...values) : undefined
}

export function acceptanceOf(results, openAfterCleanup) {
  const probes = (r) => r.name.startsWith('projects GET')
  const shared = (r) => r.name === 'projects GET, 6 visible' || r.name === 'projects GET, 10 tabs in 2 s'
  return {
    missingDurables: worst(results, 'missingDurables'),
    duplicateEntries: worst(results, 'duplicateEntries'),
    openAfterCleanup,
    anchorDriftPx: worst(results, 'anchorDriftPx'),
    fullEntryReadsAfterMount: worst(results, 'fullEntryReadsAfterMount'),
    // One connection for the whole browser, whatever the number of tabs.
    ssePerBrowser: worst(results, 'streamRequests', shared),
    probeTimeouts: worst(results, 'probeTimeouts', probes),
    probeP95Ms: worst(results, 'probeP95Ms', probes),
  }
}

// ---------------------------------------------------------------- main

async function main() {
  const args = process.argv.slice(2)
  const value = (flag) => (args.includes(flag) ? args[args.indexOf(flag) + 1] : undefined)
  const phase = value('--phase')
  if (!phase) throw new Error('usage: measure.mjs --phase <name> [--reps 5] [--baseline <json>]')
  const reps = args.includes('--reps') ? Number(value('--reps')) : 5
  const baselinePath = value('--baseline')
  if (phase === 'candidate' && baselinePath === undefined) throw new Error('a candidate is compared to a baseline: --baseline <json>')
  const sha = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: ROOT }).toString().trim()
  await buildBinaries()
  const s = new Session()
  const results = []
  let browserVersion = null
  let openAfterCleanup
  try {
    await s.start({ web: true })
    browserVersion = (await s.browser()).version()
    for (const thread of s.seeded.threads) {
      results.push(await repeat(s, `history ${thread.size}`, reps, () => historyCase(s, thread)))
    }
    for (const thread of s.seeded.threads.filter((t) => t.size >= 580)) {
      results.push(await repeat(s, `anchor ${thread.size}`, reps, () => anchorCase(s, thread)))
    }
    for (const n of [1, 4, 6]) {
      results.push(await repeat(s, `projects GET, ${n} visible`, reps, () => windowsCase(s, n)))
    }
    results.push(await repeat(s, 'projects GET, 10 tabs in 2 s', reps, () => tabsBurstCase(s)))
    results.push(await repeat(s, 'projects GET, 5 hidden after grace', reps, () => hiddenCase(s)))
    results.push(await repeat(s, 'daemon restart under 3 tabs', reps, () => recoveryCase(s)))
    results.push(await repeat(s, 'live turn, burst of 100', reps, () => liveCase(s, 'perf-burst-100')))
    results.push(await repeat(s, 'live turn, 100 spaced', reps, () => liveCase(s, 'perf-spaced-100')))
    openAfterCleanup = await leftOpen(s)
  } finally {
    await s.stop()
  }
  const out = join(HERE, 'results')
  mkdirSync(out, { recursive: true })
  const stamp = new Date().toISOString().replace(/[:.]/g, '-')
  const record = {
    phase, sha, reps, browserVersion, platform: process.platform, at: new Date().toISOString(),
    fixture: FIXTURE, acceptance: acceptanceOf(results, openAfterCleanup), results,
  }
  let verdict = ''
  let passed = true
  if (baselinePath !== undefined) {
    const answer = compare(JSON.parse(readFileSync(baselinePath, 'utf8')), record)
    passed = answer.passed
    verdict = [
      `\n**${passed ? 'Accepted' : 'Refused'}** against ${baselinePath}.\n`,
      ...answer.failures.map((f) => `- ${f}`),
      ...(answer.regressions.length ? ['\nSlower than 110% of the baseline (rerun before accepting):', ...answer.regressions.map((r) => `- ${r}`)] : []),
    ].join('\n')
  }
  writeFileSync(join(out, `${phase}-${stamp}.json`), JSON.stringify(record, null, 2))
  const md = `# ${phase} at ${sha}\n\nBrowser ${browserVersion}, ${reps} repetitions.\n\n${table(results)}\n${verdict}\n`
  writeFileSync(join(out, `${phase}-${stamp}.md`), md)
  process.stdout.write(md)
  const incomplete = results.filter((r) => r.runs.length !== reps)
  if (incomplete.length) throw new Error(`incomplete: ${incomplete.map((r) => r.name).join(', ')}`)
  if (!passed) process.exitCode = 1
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(e)
    process.exitCode = 1
  })
}
