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
  cli, profile_id: `${cli}-profile`, profile_label: `${cli} profile`, snapshot: 's1', items, marketplaces: [], stale: false, status: 'ready', ...over,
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

  expect(labels()).toContain('Plugins')
  expect(view.button('Account menu')).toBeDefined()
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

it('explains how to restore a missing CLI in Arabic', async () => {
  const person = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null } as const
  const table = answers({ person })
  const reason = 'Check the configured CLI and refresh.'
  table['GET /api/extensions/native/codex'] = page('codex', [], { status: 'unavailable', reason })
  const view = app = await startApp('/extensions?cli=codex', table, person)
  await until(() => view.text().includes('تحقّق من إعداد برنامج سطر الأوامر ثم حدّث القائمة.'))
  expect(view.text()).not.toContain(reason)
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

const catalog = [
  { name: 'claude-plugins-official', source: 'official', available: 311, installed: 2 },
  { name: 'anthropic-plugin-directory', source: 'directory', available: 4965, installed: 0 },
  { name: 'my-themes', source: 'local', available: 3, installed: 1 },
] as const

/** A fixture Core: each marketplace answers with its own rows, and every request is recorded. */
function sectioned(calls: URLSearchParams[]) {
  const table = answers()
  table['GET /api/extensions/native/claude-code'] = (request: Request) => {
    const query = new URL(request.url).searchParams
    calls.push(query)
    const own = query.get('marketplace')
    const items = own === 'claude-plugins-official'
      ? [row('Ranked plugin', { install_count: 483_000 })]
      : own === 'anthropic-plugin-directory'
        ? [row('Listed plugin', { publisher: 'acme' })]
        : own === 'my-themes' ? [row('Theme plugin')] : [row('Whole catalog row')]
    return Response.json(page('claude-code', items, { marketplaces: [...catalog] }))
  }
  return table
}

it('draws a section per marketplace from the page and reads each one by name', async () => {
  const calls: URLSearchParams[] = []
  const view = (app = await startApp('/extensions?cli=claude-code', sectioned(calls)))
  await until(() => view.text().includes('Ranked plugin') && view.text().includes('Listed plugin'))
  expect(view.text()).toContain('From Anthropic')
  expect(view.text()).toContain('Most installed')
  expect(view.text()).toContain('483K installs')
  expect(view.text()).toContain('Listed by Anthropic · built by others')
  expect(view.text()).toContain('github · acme')
  expect(view.text()).toContain('Show all 311')
  expect(view.text()).toContain('Show all 4,965')
  expect(view.text()).toContain('On this computer')
  expect(view.text()).toContain('1 installed')
  expect(view.text()).not.toContain('Popular')
  const official = calls.find(query => query.get('marketplace') === 'claude-plugins-official')!
  expect(official.get('order')).toBe('installs')
  expect(official.get('limit')).toBe('6')
  expect(calls.find(query => query.get('marketplace') === 'anthropic-plugin-directory')!.has('order')).toBe(false)
})

it('Show all opens that marketplace with its order, and a way back returns to the sections', async () => {
  const calls: URLSearchParams[] = []
  const view = (app = await startApp('/extensions?cli=claude-code', sectioned(calls)))
  await until(() => view.text().includes('Ranked plugin'))
  act(() => view.button('Show all 311')!.click())
  await until(() => calls.some(query => query.get('marketplace') === 'claude-plugins-official' && query.get('limit') === '40'))
  const full = calls.find(query => query.get('limit') === '40' && query.get('marketplace') === 'claude-plugins-official')!
  expect(full.get('order')).toBe('installs')
  await until(() => view.button('All marketplaces') !== undefined)
  // The opened marketplace keeps its section's title and owner line, and its place is in the URL.
  const search = new URLSearchParams(window.location.search)
  expect(search.get('marketplace')).toBe('claude-plugins-official')
  expect(search.get('order')).toBe('installs')
  expect([...document.querySelectorAll('h2')].map(h => h.textContent)).toContain('Most installed')
  expect([...document.querySelectorAll('h2')].map(h => h.textContent)).not.toContain('claude-plugins-official')
  expect(view.text()).toContain('From Anthropic')
  expect(view.text()).not.toContain('Plugin directory')
  expect(view.text()).toContain('483K installs')
  act(() => view.button('All marketplaces')!.click())
  await until(() => view.text().includes('Plugin directory'))
  expect(new URLSearchParams(window.location.search).has('marketplace')).toBe(false)
})

it('a reload of an opened marketplace reads it again in its order', async () => {
  const calls: URLSearchParams[] = []
  const view = (app = await startApp('/extensions?cli=claude-code&marketplace=claude-plugins-official&order=installs', sectioned(calls)))
  await until(() => view.button('All marketplaces') !== undefined && view.text().includes('Ranked plugin'))
  const full = calls.find(query => query.get('limit') === '40' && query.get('marketplace') === 'claude-plugins-official')!
  expect(full.get('order')).toBe('installs')
  expect(view.text()).not.toContain('Plugin directory')
})

it('the sections offer no Load more', async () => {
  const calls: URLSearchParams[] = []
  const table = answers()
  table['GET /api/extensions/native/claude-code'] = (request: Request) => {
    const query = new URL(request.url).searchParams
    calls.push(query)
    return Response.json(page('claude-code', [row('Any row')], {
      next: query.has('marketplace') ? null : 'c2',
      marketplaces: [...catalog],
    }))
  }
  const view = (app = await startApp('/extensions?cli=claude-code', table))
  await until(() => view.text().includes('my-themes') && view.text().includes('Most installed'))
  expect(view.button('Load more')).toBeUndefined()
  expect(view.button('Refresh list')).toBeDefined()
})

it('a search result shows what Core says of its reach, and two rows of one name show their scope', async () => {
  const table = answers()
  table['GET /api/extensions/native/claude-code'] = (request: Request) => {
    const query = new URL(request.url).searchParams
    if (query.get('tab') === 'installed') {
      return Response.json(page('claude-code', [
        row('typescript-lsp', { key: 'k-user', installed: true, scope: 'user' }),
        row('typescript-lsp', { key: 'k-project', installed: true, scope: 'project' }),
        row('solo', { installed: true, scope: 'user' }),
      ]))
    }
    return Response.json(page('claude-code', [row('Found plugin', { install_count: 1_200, publisher: 'acme' })]))
  }
  const view = (app = await startApp('/extensions?cli=claude-code&q=found', table))
  await until(() => view.text().includes('Found plugin'))
  expect(view.text()).toContain('1.2K installs · github · acme')
  act(() => [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find(tab => tab.textContent?.startsWith('Installed'))!.click())
  await until(() => view.text().includes('solo'))
  const labels = [...document.querySelectorAll('[data-row-key]')].map(rowEl => rowEl.textContent ?? '')
  expect(labels.find(text => text.includes('typescript-lsp') && text.includes('User'))).toBeDefined()
  expect(labels.find(text => text.includes('typescript-lsp') && text.includes('Project'))).toBeDefined()
  expect(labels.find(text => text.includes('solo'))).not.toContain('User')
})

it('search rows of one name from different marketplaces show their source, never a scope', async () => {
  const table = answers()
  table['GET /api/extensions/native/claude-code'] = page('claude-code', [
    row('github', { key: 'k-official', marketplace: 'claude-plugins-official' }),
    row('github', { key: 'k-directory', marketplace: 'anthropic-plugin-directory' }),
    row('github', { key: 'k-local', marketplace: 'my-themes' }),
  ], { marketplaces: [...catalog] })
  const view = (app = await startApp('/extensions?cli=claude-code&q=github', table))
  await until(() => view.text().includes('Search results') && document.querySelector('[data-row-key="k-local"]') !== null)
  const tag = (key: string) => document.querySelector(`[data-row-key="${key}"]`)?.textContent ?? ''
  expect(tag('k-official')).toContain('Official')
  expect(tag('k-directory')).toContain('Directory')
  expect(tag('k-local')).toContain('my-themes')
  for (const key of ['k-official', 'k-directory', 'k-local']) expect(tag(key)).not.toContain('User')
})

it('a local card opens its marketplace in name order', async () => {
  const calls: URLSearchParams[] = []
  const view = (app = await startApp('/extensions?cli=claude-code', sectioned(calls)))
  await until(() => view.text().includes('my-themes'))
  act(() => [...document.querySelectorAll('button')].find(b => b.textContent?.includes('my-themes'))!.click())
  await until(() => calls.some(query => query.get('marketplace') === 'my-themes' && query.get('limit') === '40'))
  expect(calls.find(query => query.get('marketplace') === 'my-themes' && query.get('limit') === '40')!.has('order')).toBe(false)
})

it('draws no section for a marketplace Core does not list, and a search keeps one list', async () => {
  const calls: URLSearchParams[] = []
  const table = sectioned(calls)
  table['GET /api/extensions/native/codex'] = page('codex', [row('Codex row')], { marketplaces: [catalog[1]] })
  const view = (app = await startApp('/extensions?cli=codex', table))
  await until(() => view.text().includes('Plugin directory'))
  expect(view.text()).not.toContain('Most installed')
  expect(view.text()).not.toContain('On this computer')
  act(() => view.button('Claude Code')!.click())
  await until(() => view.text().includes('Most installed'))
  typeInto(document.querySelector<HTMLInputElement>('input[type="search"][aria-label^="Search Claude"]')!, 'theme')
  await until(() => view.text().includes('Search results'))
  expect(view.text()).not.toContain('Most installed')
  expect(calls.at(-1)!.has('marketplace')).toBe(false)
})
