// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { threadFixture } from '@/test/contract-fixtures'
import { startApp, until, type TestApp } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

it('previews and approves the exact linked mockup after a newer revision appears', async () => {
  const table = answers()
  const base = '/api/projects/p1/mockups'
  const exact = `${base}/m1/revisions/1`
  const saved = {
    project_id: 'p1', mockup_id: 'm1', revision: 1, screen_id: 'E1', screen_name: 'Sign in', screen_revision: 2,
    design_thread_id: 'd1', created_at: '2026-12-11', approved_at: null, entry_file: 'index.html',
    regions: [], files: ['index.html', 'add-error.html'].map(path => ({
      path, media_type: 'text/html', bytes: 12, sha256: 'fixture',
    })),
  }
  table[`GET ${base}`] = { items: [{ ...saved, revision: 2 }, saved], next: null }
  table[`GET ${exact}`] = saved
  table[`POST ${exact}/approve`] = () => {
    const approved = { ...saved, approved_at: '2026-12-11T00:00:00Z' }
    table[`GET ${exact}`] = approved
    return Response.json(approved)
  }
  const view = (app = await startApp('/projects/p1/state?view=mockups&mockup_id=m1&revision=1', table))
  const page = (file: string) => `/mockup/p1/m1/1/${file}"></iframe>`
  await until(() => document.querySelector('iframe')?.getAttribute('srcdoc')?.includes(page('index.html')) === true)
  const preview = document.querySelector('iframe')!
  expect(preview.getAttribute('sandbox')).toBe('allow-scripts allow-forms')
  expect(preview.getAttribute('srcdoc')).toMatch(/frame-src \S+\/mockup\/p1\/m1\/1\/;/)
  expect(preview.getAttribute('srcdoc')).not.toContain('allow-same-origin')
  const pages = view.container.querySelector<HTMLSelectElement>('select[aria-label="Mockup page"]')!
  await act(async () => {
    pages.value = 'add-error.html'
    pages.dispatchEvent(new Event('change', { bubbles: true }))
  })
  await until(() => document.querySelector('iframe')?.getAttribute('srcdoc')?.includes(page('add-error.html')) === true)
  const screen = view.container.querySelector('a[href*="view=screens"][href*="element=E1"]')
  expect(screen?.getAttribute('href')).toContain('revision=2')
  expect(screen?.textContent).toBe('Sign in')
  const frame = document.querySelector('iframe')
  expect(frame?.getAttribute('title')).toBe('Mockup of Sign in, v1')
  // The frame takes the pane's remaining height; jsdom has no layout, so read the class.
  expect(frame?.className).toContain('flex-1')
  await act(async () => view.button('Approve mockup v1')!.click())
  await until(() => view.calls.includes(`POST ${exact}/approve`))
  expect(view.bodies).toContainEqual(expect.objectContaining({ expected_screen_revision: 2 }))
})

it('a browser that drops the frame\'s requests gets the page written in, and its links still open pages', async () => {
  const table = answers()
  const base = '/api/projects/p1/mockups'
  const saved = {
    project_id: 'p1', mockup_id: 'm1', revision: 1, screen_id: 'E1', screen_name: 'Sign in', screen_revision: 2,
    design_thread_id: 'd1', created_at: '2026-12-11', approved_at: null, entry_file: 'index.html', regions: [],
    files: ['index.html', 'two.html'].map(path => ({ path, media_type: 'text/html', bytes: 12, sha256: 'fixture' })),
  }
  table[`GET ${base}`] = { items: [saved], next: null }
  table[`GET ${base}/m1/revisions/1`] = saved
  for (const name of ['index', 'two']) table[`GET /mockup/p1/m1/1/${name}.html`] = () => new Response(`<h1>Page ${name}</h1>`)
  app = await startApp('/projects/p1/state?view=mockups&mockup_id=m1&revision=1', table)
  const preview = () => app!.container.querySelector<HTMLIFrameElement>('iframe[title^="Mockup of"]')
  const asking = () => [...document.querySelectorAll<HTMLIFrameElement>('body > iframe[hidden]')].at(-1)
  const say = (source: Window | null, data: unknown) => act(async () => { window.dispatchEvent(new MessageEvent('message', { data, source })) })
  await until(() => asking() !== undefined && preview() !== null)
  expect(preview()!.srcdoc).toContain('src="http')
  await say(asking()!.contentWindow, { shadowsProbe: 'dropped' })
  await until(() => preview()!.srcdoc.includes('Page index'))
  expect(preview()!.getAttribute('sandbox')).toBe('allow-scripts allow-forms')
  expect(preview()!.srcdoc).not.toContain('allow-same-origin')
  // Nothing on the daemon is within the page's reach.
  expect(/content="([^"]+)"/.exec(preview()!.srcdoc)![1]).not.toMatch(/http|'self'|\*/)
  const inner = {} as Window
  Object.defineProperty(preview()!, 'contentWindow', { value: { frames: [inner] } })
  await say(inner, { shadowsMockup: { open: 'elsewhere.html' } })
  await say(inner, { shadowsMockup: { open: 'two.html' } })
  await until(() => preview()!.srcdoc.includes('Page two'))
  expect(app.container.querySelector<HTMLSelectElement>('select[aria-label="Mockup page"]')!.value).toBe('two.html')
})

it('returns a stale design to the Planner that offered it', async () => {
  const table = answers()
  const base = '/api/projects/p1/mockups'
  const exact = `${base}/m1/revisions/1`
  const design = { ...threadFixture, id: 'd1', design_parent_thread_id: 't1' }
  table['GET /api/projects/p1/threads'] = [threadFixture, design]
  table['GET /api/threads/d1'] = design
  const draft = {
    mockup_id: 'm1', revision: 1, screen_id: 'E1', screen_revision: 2, design_thread_id: design.id,
    entry_file: 'index.html', files: [{ path: 'index.html', media_type: 'text/html' }],
  }
  table[`GET ${base}`] = { items: [draft], next: null }
  table[`GET ${exact}`] = draft
  table[`POST ${exact}/approve`] = () => Response.json({
    code: 'REVISION_CONFLICT', message: 'Screen changed', current_revision: 3,
  }, { status: 409 })
  const view = (app = await startApp('/projects/p1/state?view=mockups&mockup_id=m1&revision=1', table))
  await until(() => view.button('Approve mockup v1')?.disabled === false)
  await act(async () => view.button('Approve mockup v1')!.click())
  await until(() => [...view.container.querySelectorAll('a')].some(link =>
    link.textContent === 'Back to Planner' && link.getAttribute('href') === '/projects/p1/threads/t1'))
})
