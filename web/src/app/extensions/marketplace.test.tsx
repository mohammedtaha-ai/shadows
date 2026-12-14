// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { NativeItem, NativePage } from '@/api/native-extensions'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, typeInto, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

const row = (name: string, over: Partial<NativeItem> = {}): NativeItem => ({
  key: `k-${name}`, name, description: `${name} description`, kind: 'plugin', marketplace: 'official',
  revision: 'r1', installed: false, scope: 'user', availability: 'ready', ...over,
})
const page = (cli: 'codex' | 'claude-code', items: NativeItem[], over: Partial<NativePage> = {}): NativePage => ({
  cli, profile_id: `${cli}-profile`, profile_label: `${cli} profile`, snapshot: 's1', items, stale: false, status: 'ready', ...over,
})
const labels = () => [...document.querySelectorAll('#app-sidebar a, #app-sidebar button')]
  .map(el => el.textContent?.trim() ?? '').filter(text => text !== '')

it('late_codex_page_cannot_replace_claude', async () => {
  let releaseCodex!: (response: Response) => void
  const table = answers()
  table['GET /api/extensions/native/codex'] = (request: Request) => {
    if (new URL(request.url).searchParams.get('cursor') === null) {
      return Response.json(page('codex', [row('Codex row')], { next: 'c2' }))
    }
    return new Promise<Response>(resolve => { releaseCodex = resolve })
  }
  table['GET /api/extensions/native/claude-code'] = (request: Request) =>
    Response.json(new URL(request.url).searchParams.get('q') === 'claude'
      ? page('claude-code', [row('Claude result', { installed: true })])
      : page('claude-code', [row('Claude first')]))
  const view = (app = await startApp('/extensions?cli=codex', table))
  await until(() => view.text().includes('Codex row'))
  act(() => view.button('Load more')!.click())
  await until(() => releaseCodex !== undefined)

  act(() => view.button('Claude Code')!.click())
  await until(() => view.text().includes('Claude first'))
  const search = document.querySelector<HTMLInputElement>('input[type="search"][aria-label^="Search Claude"]')!
  typeInto(search, 'claude')
  await until(() => view.text().includes('Claude result'))
  await act(async () => releaseCodex(Response.json(page('codex', [row('Late Codex row')]))))

  expect(labels().slice(-2)).toEqual(['Extensions', 'Settings'])
  expect(view.text()).toContain('Claude result')
  expect(view.text()).toContain('Installed')
  expect(view.text()).not.toContain('Late Codex row')
  expect(view.calls.filter(call => call.startsWith('POST '))).toEqual([])
})

it('a timed out provider explains itself and leaves the other usable', async () => {
  const table = answers()
  table['GET /api/extensions/native/codex'] = page('codex', [], { status: 'timeout', reason: 'No answer in 10 seconds.' })
  table['GET /api/extensions/native/claude-code'] = page('claude-code', [row('Works')])
  const view = (app = await startApp('/extensions?cli=codex', table))
  await until(() => view.text().includes('Codex did not answer in time.'))
  expect(view.text()).toContain('No answer in 10 seconds.')
  expect(view.button('Retry')).toBeDefined()
  act(() => view.button('Claude Code')!.click())
  await until(() => view.text().includes('Works'))
})

it('a retry or a refresh in flight shows that Core is reading', async () => {
  let release!: (response: Response) => void
  const table = answers()
  table['GET /api/extensions/native/codex'] = (request: Request) => {
    if (new URL(request.url).searchParams.get('refresh') === null) {
      return Response.json(page('codex', [], { status: 'timeout', reason: 'No answer in 120 seconds.' }))
    }
    return new Promise<Response>(resolve => { release = resolve })
  }
  const view = (app = await startApp('/extensions?cli=codex', table))
  await until(() => view.text().includes('Codex did not answer in time.'))

  act(() => view.button('Retry')!.click())
  await until(() => document.querySelector('[role="status"][aria-label="Loading Codex extensions…"]') !== null)
  expect(view.text()).not.toContain('Codex did not answer in time.')
  await until(() => release !== undefined)
  await act(async () => release(Response.json(page('codex', [row('Codex row')]))))
  await until(() => view.text().includes('Codex row'))

  const refresh = view.button('Refresh list')!
  expect(refresh.textContent?.trim()).toBe('')
  const first = release
  act(() => refresh.click())
  await until(() => release !== first)
  await until(() => refresh.getAttribute('aria-busy') === 'true')
  expect(refresh.querySelector('svg')?.getAttribute('class')).toContain('animate-spin')
  expect(view.text()).toContain('Codex row')
  await act(async () => release(Response.json(page('codex', [row('Fresh row')]))))
  await until(() => view.text().includes('Fresh row'))
  expect(refresh.getAttribute('aria-busy')).not.toBe('true')
})

it('an empty search offers Clear and an empty catalog says so', async () => {
  const table = answers()
  table['GET /api/extensions/native/claude-code'] = page('claude-code', [])
  const view = (app = await startApp('/extensions?q=zzz', table))
  await until(() => view.text().includes('No extensions match'))
  act(() => view.button('Clear search')!.click())
  await until(() => view.text().includes('Claude Code lists no extensions.'))
})
