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
    project_id: 'p1', mockup_id: 'm1', revision: 1, screen_id: 'E1', screen_revision: 2,
    design_thread_id: 'd1', created_at: '2026-12-11', approved_at: null, entry_file: 'index.html',
    regions: [], files: ['index.html', 'add-error.html'].map(path => ({
      path, media_type: 'text/html', bytes: 12, sha256: 'fixture',
    })),
  }
  table[`GET ${base}`] = { items: [{ ...saved, revision: 2 }, saved], next: null }
  table[`GET ${exact}`] = saved
  const html = '<!doctype html><p title="a &amp; b">Saved design version 1</p><script>let v=1</script>'
  table[`GET ${exact}/preview`] = () => new Response(html, {
    headers: { 'Content-Type': 'text/html' },
  })
  table[`POST ${exact}/approve`] = () => {
    const approved = { ...saved, approved_at: '2026-12-11T00:00:00Z' }
    table[`GET ${exact}`] = approved
    return Response.json(approved)
  }
  const view = (app = await startApp('/projects/p1/state?view=mockups&mockup_id=m1&revision=1', table))
  await until(() => document.querySelector('iframe')?.getAttribute('srcdoc') === html)
  const preview = document.querySelector('iframe')
  expect(preview?.getAttribute('sandbox')).toBe('')
  expect(preview?.getAttribute('src')).toBeNull()
  await act(async () => view.button('Run JavaScript')!.click())
  const interactive = document.querySelector('iframe')
  expect(interactive?.getAttribute('sandbox')).toBe('allow-scripts')
  expect(interactive?.getAttribute('srcdoc')).toContain('frame-src about:')
  expect(interactive?.getAttribute('srcdoc')).toContain('Saved design version 1')
  expect(interactive?.getAttribute('srcdoc')).not.toContain('<script>')
  expect(interactive?.getAttribute('srcdoc')).not.toContain('allow-same-origin')
  await act(async () => view.button('Stop JavaScript')!.click())
  expect(document.querySelector('iframe')?.getAttribute('sandbox')).toBe('')
  expect(document.querySelector('iframe')?.getAttribute('srcdoc')).toBe(html)
  await act(async () => view.button('Run JavaScript')!.click())
  const page = view.container.querySelector<HTMLSelectElement>('select[aria-label="Mockup page"]')!
  await act(async () => {
    page.value = 'add-error.html'
    page.dispatchEvent(new Event('change', { bubbles: true }))
  })
  await until(() => document.querySelector('iframe')?.getAttribute('sandbox') === '')
  expect(view.button('Run JavaScript')).toBeTruthy()
  expect(view.calls).toContain(`GET ${exact}/preview`)
  expect(view.container.querySelector('a[href*="view=screens"][href*="element=E1"]')?.getAttribute('href'))
    .toContain('revision=2')
  const screen = view.container.querySelector('a[href*="view=screens"][href*="element=E1"]')
  expect(screen?.textContent).toBe('Screen E1 · r2')
  expect(screen?.getAttribute('title')).toBe('Screen revision 2')
  const frame = document.querySelector('iframe')
  expect(frame?.getAttribute('title')).toBe('Mockup E1 v1')
  // The frame takes the pane's remaining height; jsdom has no layout, so read the class.
  expect(frame?.className).toContain('flex-1')
  await act(async () => view.button('Approve mockup v1')!.click())
  await until(() => view.calls.includes(`POST ${exact}/approve`))
  expect(view.bodies).toContainEqual(expect.objectContaining({ expected_screen_revision: 2 }))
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
  table[`GET ${exact}/preview`] = () => new Response('<p>Draft</p>')
  table[`POST ${exact}/approve`] = () => Response.json({
    code: 'REVISION_CONFLICT', message: 'Screen changed', current_revision: 3,
  }, { status: 409 })
  const view = (app = await startApp('/projects/p1/state?view=mockups&mockup_id=m1&revision=1', table))
  await until(() => view.button('Approve mockup v1')?.disabled === false)
  await act(async () => view.button('Approve mockup v1')!.click())
  await until(() => [...view.container.querySelectorAll('a')].some(link =>
    link.textContent === 'Back to Planner' && link.getAttribute('href') === '/projects/p1/threads/t1'))
})
