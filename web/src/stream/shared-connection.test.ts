// @vitest-environment happy-dom
/// <reference types="node" />
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { Subscriptions } from '@/api/streams'
import { FakeSource } from '@/test/fake-event-source'
import { Hub } from './shared-connection.worker'
import { PortClient, StreamConnection, type StreamApi } from './shared-connection'

const realTimeout = globalThis.setTimeout
let sockets: FakeSource[]
let puts: Subscriptions[]
let hub: Hub
const open: MessageChannel[] = []

const settle = async () => {
  for (let i = 0; i < 3; i++) {
    await vi.advanceTimersByTimeAsync(0)
    await new Promise(resolve => realTimeout(resolve, 3))
  }
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] })
  sockets = []
  puts = []
  vi.stubGlobal('EventSource', class extends FakeSource {
    constructor(url: string) {
      super(url)
      sockets.push(this)
    }
  })
  const api: StreamApi = {
    url: 'http://core/api/streams',
    replace: async body => { puts.push(structuredClone(body)); return { revision: body.revision } },
    stale: () => false,
    lost: () => false,
  }
  hub = new Hub(onPing => new StreamConnection(api, onPing))
})
afterEach(() => {
  for (const channel of open.splice(0)) { channel.port1.close(); channel.port2.close() }
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

function tab() {
  const channel = new MessageChannel()
  open.push(channel)
  hub.attach(channel.port1)
  return { client: new PortClient(channel.port2), port: channel.port2 }
}
const ready = async (i = 0) => {
  sockets[i].emit('ready', JSON.stringify({ connection_id: `id${i}`, version: 2 }))
  await settle()
}
const frame = (i: number, target: Subscriptions['subscriptions'][number], event = 'durable', data = '{}') =>
  sockets[i].emit('frame', JSON.stringify({ ...target, event, data }))
const listen = (source: ReturnType<PortClient['subscribe']>) => {
  const heard: string[] = []
  for (const type of ['durable', 'caught-up', 'error']) {
    source.addEventListener(type, (event: Event) => heard.push(`${type}:${(event as MessageEvent).data ?? ''}`))
  }
  return heard
}

it('two tabs, one EventSource', async () => {
  const a = tab(), b = tab()
  a.client.subscribe('thread', 't', 0)
  b.client.subscribe('project', 'p', 0)
  await settle()
  expect(sockets).toHaveLength(1)
  await ready()
  expect(puts).toHaveLength(1)
  expect(puts[0].subscriptions.map(s => s.view)).toEqual([1, 2])
})

it('the same thread in two tabs gets two views with their own cursors', async () => {
  const a = tab(), b = tab()
  const heardA = listen(a.client.subscribe('thread', 't', 0))
  const heardB = listen(b.client.subscribe('thread', 't', 7))
  await settle()
  await ready()
  const [first, second] = puts[0].subscriptions
  expect([first.after, second.after]).toEqual([0, 7])
  expect(first.view).not.toBe(second.view)
  frame(0, second, 'durable', '"for b"')
  await settle()
  expect(heardA).toEqual([])
  expect(heardB).toEqual(['durable:"for b"'])
})

it('a tab that leaves releases only its views, and the last view closes the connection', async () => {
  const a = tab(), b = tab()
  a.client.subscribe('thread', 't', 0)
  b.client.subscribe('thread', 't', 3)
  await settle()
  await ready()
  a.client.bye()
  await settle()
  expect(puts.at(-1)!.subscriptions.map(s => s.after)).toEqual([3])
  expect(sockets[0].closed).toBe(false)
  b.client.bye()
  await settle()
  expect(sockets[0].closed).toBe(true)
})

it('a broken connection sends error to every key of every tab, each reconnects from its own cursor', async () => {
  const a = tab(), b = tab()
  const cursors = new Map<string, number>([['a', 2], ['b', 9]])
  const follow = (name: string, client: PortClient, kind: 'thread' | 'project') => {
    const connect = () => {
      const source = client.subscribe(kind, 't', cursors.get(name)!)
      source.addEventListener('error', () => { source.close(); connect() })
    }
    connect()
  }
  follow('a', a.client, 'thread')
  follow('b', b.client, 'thread')
  await settle()
  await ready()
  sockets[0].fail()
  await settle()
  expect(sockets).toHaveLength(2)
  await ready(1)
  expect(puts.at(-1)!.connection_id).toBe('id1')
  expect(puts.at(-1)!.subscriptions.map(s => s.after).sort()).toEqual([2, 9])
})

it('a tab silent for 30 s is dropped', async () => {
  const channel = new MessageChannel()
  open.push(channel)
  hub.attach(channel.port1)
  channel.port2.postMessage({ type: 'subscribe', key: '["thread","t"]', kind: 'thread', id: 't', after: 0 })
  await settle()
  await ready()
  expect(sockets[0].closed).toBe(false)
  await vi.advanceTimersByTimeAsync(30_001)
  expect(sockets[0].closed).toBe(true)
})

// A browser slows a hidden tab's own clock to one beat a minute, and stops it when it puts the tab to sleep.
it("a tab whose clock is slowed keeps its views by answering Core's pings", async () => {
  const a = tab()
  const heard = listen(a.client.subscribe('project', 'p', 0))
  await settle()
  await ready()
  // Its beat never goes out again; the messages that reach it do.
  const send = a.port.postMessage.bind(a.port)
  let answering = false
  a.port.postMessage = (message: { type: string }) => { if (message.type !== 'alive' || answering) send(message) }
  const receive = a.port.onmessage!
  a.port.onmessage = event => { answering = true; receive.call(a.port, event); answering = false }
  for (let i = 0; i < 4; i++) {
    await vi.advanceTimersByTimeAsync(15_000)
    sockets[0].emit('ping')
    await settle()
  }
  frame(0, puts.at(-1)!.subscriptions[0])
  await settle()
  expect(heard).toEqual(['durable:{}'])
})

it('a tab dropped while it slept is told, and is taken back when it speaks again', async () => {
  const channel = new MessageChannel()
  open.push(channel)
  hub.attach(channel.port1)
  const told: unknown[] = []
  channel.port2.onmessage = event => { told.push(event.data) }
  const ask = { type: 'subscribe', key: '["project","p"]', kind: 'project', id: 'p' }
  channel.port2.postMessage({ ...ask, after: 0 })
  await settle()
  await ready()
  await vi.advanceTimersByTimeAsync(30_001)
  await settle()
  expect(told).toEqual([{ type: 'error', key: ask.key }])
  channel.port2.postMessage({ ...ask, after: 4 })
  await settle()
  await ready(1)
  expect(puts.at(-1)!.subscriptions.map(s => s.after)).toEqual([4])
})

it('frames of a stale generation or unknown view are ignored', async () => {
  const a = tab()
  const heard = listen(a.client.subscribe('thread', 't', 0))
  await settle()
  await ready()
  const target = puts[0].subscriptions[0]
  frame(0, { ...target, generation: target.generation + 1 })
  frame(0, { ...target, view: target.view + 5 })
  frame(0, { ...target, id: 'other' })
  await settle()
  expect(heard).toEqual([])
  frame(0, target)
  await settle()
  expect(heard).toEqual(['durable:{}'])
})

it("a tab sees Core's ping as alive and a silent worker as error after 45 s", async () => {
  const a = tab()
  const heard = listen(a.client.subscribe('thread', 't', 0))
  await settle()
  await ready()
  await vi.advanceTimersByTimeAsync(40_000)
  sockets[0].emit('ping')
  await settle()
  await vi.advanceTimersByTimeAsync(40_000)
  expect(heard).toEqual([])
  const lone = new MessageChannel()
  open.push(lone)
  const silent = new PortClient(lone.port2)
  const quiet = listen(silent.subscribe('thread', 'x', 0))
  await vi.advanceTimersByTimeAsync(45_001)
  expect(quiet).toEqual(['error:'])
})

// The worker must load where there is no page: no React, no query cache, no DOM.
it('the worker imports no React, query cache or DOM module', () => {
  const root = path.resolve(import.meta.dirname, '..')
  const resolve = (from: string, specifier: string) => {
    const base = specifier.startsWith('@/') ? path.join(root, specifier.slice(2)) : path.resolve(path.dirname(from), specifier)
    return [`${base}.ts`, path.join(base, 'index.ts')].find(existsSync)
  }
  const seen = new Set<string>(), problems: string[] = []
  const visit = (file: string) => {
    if (seen.has(file)) return
    seen.add(file)
    const text = readFileSync(file, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '')
    if (/\b(window|document|localStorage|sessionStorage)\b/.test(text)) problems.push(`${file} reaches the DOM`)
    const runtime = [...text.matchAll(/^\s*(?:import|export)\s+(?!type\b)(?:[^'"]*?from\s+)?['"]([^'"]+)['"]/gm), ...text.matchAll(/import\(\s*['"]([^'"]+)['"]\s*\)/g)]
    for (const [, specifier] of runtime) {
      if (/^(react|react-dom|@tanstack\/)/.test(specifier) || /^@\/(app|components)\//.test(specifier)) problems.push(`${file} imports ${specifier}`)
      else if (/^(\.|@\/)/.test(specifier)) {
        const next = resolve(file, specifier)
        if (next && !next.endsWith('.d.ts')) visit(next)
      }
    }
  }
  visit(path.join(root, 'stream/shared-connection.worker.ts'))
  expect(problems).toEqual([])
  expect([...seen].map(file => path.relative(root, file).replaceAll('\\', '/'))).toContain('api/streams.ts')
})
