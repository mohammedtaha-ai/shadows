// @vitest-environment happy-dom
import { loadTestRouter } from '@/test/load-router'
import { act } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import { savePersonAnswer, type Person } from '@/api/person'
import { projectFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { until } from '@/test/test-app'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const person = (language: 'en' | 'ar'): Person => ({ name: 'Mohammed', aylul_calls_me: 'Abu Taha', language, theme: 'system', updated_at: null })
const connection = {
  id: 'c1', name: 'Laptop', project_ids: ['p1'], project_revision: 0,
  created_at: '2026-11-28T00:00:00Z', revoked_at: null,
  wait_url: 'http://127.0.0.1:4318/api/external/task-wait',
}
let unmount: (() => void) | null = null
afterEach(() => { unmount?.(); unmount = null; vi.unstubAllGlobals() })

/** Mounts the real routes under the real provider over a saved person. */
async function open(saved: Person, held = connection) {
  const routes: Record<string, unknown> = {
    ...answers({ person: saved }),
    'GET /api/projects': [projectFixture],
    'GET /api/external-connections': [held],
  }
  vi.stubGlobal('fetch', async (request: Request) => {
    const answer = routes[`${request.method} ${new URL(request.url).pathname}`]
    if (answer === undefined) return new Response('no such route', { status: 404 })
    return typeof answer === 'function' ? (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
  })
  window.history.replaceState(null, '', '/?settings=external-agents')
  const { I18nProvider } = await import('@/i18n')
  const router = await loadTestRouter()
  const { RouterProvider } = await import('@tanstack/react-router')
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  await savePersonAnswer(client, saved)
  const host = document.createElement('div'); document.body.append(host)
  const root: Root = createRoot(host)
  unmount = () => { act(() => root.unmount()); host.remove() }
  await act(async () => {
    root.render(<QueryClientProvider client={client}><I18nProvider><RouterProvider router={router} /></I18nProvider></QueryClientProvider>)
  })
  await act(async () => { await router.load() })
}
const text = () => document.body.textContent ?? ''
const button = (label: string) => [...document.querySelectorAll('button')].find(b => b.textContent === label)

it('shows the section in Arabic and keeps the scripts and urls left-to-right', async () => {
  await open(person('ar'))
  await until(() => button('خطافات الانتظار') !== undefined)
  expect(document.querySelector('form')!.getAttribute('aria-label')).toBe('إنشاء اتصال خارجي')
  expect(document.querySelector(`button[aria-label="إلغاء الاتصال ${connection.name}"]`)).not.toBeNull()
  expect(text()).toContain('الاتصالات')
  expect(text()).not.toContain('Connection name')
  act(() => button('خطافات الانتظار')!.click())
  const panel = document.querySelector('[aria-label="خطافات الانتظار"]')!
  expect(panel.textContent).toContain('لا تحتوي الملفات على رمز')
  expect(panel.textContent).toContain('SHADOWS_TOKEN')
  const pres = [...panel.querySelectorAll('pre')]
  expect(pres.length).toBeGreaterThan(0)
  expect(pres.every(pre => pre.getAttribute('dir') === 'ltr')).toBe(true)
  expect(pres[0]!.textContent).toBe(connection.wait_url)
})

it('keeps each project of a connection in its own direction, in the order it was given', async () => {
  await open(person('ar'), { ...connection, project_ids: ['p1', 'gone'] })
  await until(() => text().includes(`${projectFixture.name}، مشروع محذوف`))
  expect([...document.querySelectorAll('li bdi')].map(name => name.textContent)).toEqual([projectFixture.name, 'مشروع محذوف'])
  expect(document.querySelector<HTMLInputElement>('form input[type="text"]')!.dir).toBe('auto')
})

it('shows the same section in English with the text unchanged', async () => {
  await open(person('en'))
  await until(() => button('Wait hooks') !== undefined)
  expect(document.querySelector('form')!.getAttribute('aria-label')).toBe('Create external connection')
  expect(document.querySelector(`button[aria-label="Revoke connection ${connection.name}"]`)).not.toBeNull()
  act(() => button('Wait hooks')!.click())
  expect(text()).toContain('The files hold no token. The script reads SHADOWS_TOKEN, this connection\'s token saved')
  expect(text()).toContain('Script, save as ')
})
