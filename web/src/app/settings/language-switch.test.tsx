// @vitest-environment happy-dom
import { loadTestRouter } from '@/test/load-router'
import { act } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import { personKeys, personQuery, savePersonAnswer, type Person } from '@/api/person'
import { answers } from '@/test/fake-daemon'
import { until, type Answer } from '@/test/test-app'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const person: Person = { name: 'Mohammed', aylul_calls_me: 'Abu Taha', language: 'en', theme: 'system', updated_at: null }
let unmount: (() => void) | null = null
afterEach(() => { unmount?.(); unmount = null; vi.unstubAllGlobals() })

const select = () => document.querySelector<HTMLSelectElement>('select')!
function choose(value: string) { act(() => { select().value = value; select().dispatchEvent(new Event('change', { bubbles: true })) }) }
const title = () => document.querySelector('[data-slot="dialog-title"]')?.textContent

/** Mounts the real app routes under the real provider over a saved person. */
async function open(saved: Person, overrides: Record<string, Answer> = {}) {
  const routes = { ...answers({ person: saved }), ...overrides }
  const bodies: unknown[] = []
  vi.stubGlobal('fetch', async (request: Request) => {
    const text = await request.clone().text()
    if (text !== '') bodies.push(JSON.parse(text))
    const answer = routes[`${request.method} ${new URL(request.url).pathname}`]
    if (answer === undefined) return new Response('no such route', { status: 404 })
    return typeof answer === 'function' ? (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
  })
  window.history.replaceState(null, '', '/?settings=general')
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
  await until(() => document.querySelector('select') !== null)
  return { bodies, client }
}

it('offers Default, English and Arabic and sends ar, then null', async () => {
  const { bodies } = await open(person)
  expect([...select().options].map(option => option.textContent)).toEqual(['Default (English)', 'English', 'العربية'])
  choose('ar')
  await until(() => bodies.length === 1)
  expect(bodies[0]).toEqual({ command_id: expect.any(String), language: 'ar' })
  await until(() => select().disabled === false && !document.body.textContent!.includes('Saving…') && !document.body.textContent!.includes('جارٍ الحفظ'))
  choose('')
  await until(() => bodies.length === 2)
  expect(bodies[1]).toEqual({ command_id: expect.any(String), language: null })
  await until(() => select().getAttribute('aria-label') === 'Language')
})

it('Arabic shows before the save answers and stays after it', async () => {
  let finish!: (response: Response) => void
  const { bodies, client } = await open(person, { 'PATCH /api/me': () => new Promise<Response>(resolve => { finish = resolve }) })
  expect(title()).toBe('Appearance & language')
  choose('ar')
  await until(() => bodies.length === 1)
  expect(select().getAttribute('aria-label')).toBe('اللغة')
  expect(title()).toBe('المظهر واللغة')
  expect(document.documentElement.dir).toBe('rtl')
  await act(async () => finish(Response.json({ ...person, language: 'ar' })))
  await until(() => client.getQueryData<Person>(personKeys.record())?.language === 'ar')
  expect(select().getAttribute('aria-label')).toBe('اللغة')
  expect(document.querySelector('form')?.getAttribute('aria-label')).toBe('التفضيلات العامة')
  expect(document.querySelector('nav[aria-label="أقسام الإعدادات"]')?.getAttribute('aria-label')).toBe('أقسام الإعدادات')
  expect(document.querySelector('[role="radiogroup"]')?.getAttribute('aria-label')).toBe('المظهر')
})

it('a saved Arabic person sees Arabic and Default returns to English', async () => {
  const { bodies, client } = await open({ ...person, language: 'ar' })
  expect(select().value).toBe('ar')
  expect(title()).toBe('المظهر واللغة')
  choose('')
  await until(() => bodies.length === 1)
  expect(bodies[0]).toEqual({ command_id: expect.any(String), language: null })
  await until(() => client.getQueryData<Person>(personQuery.queryKey)?.language === null)
  await until(() => title() === 'Appearance & language')
  expect(select().getAttribute('aria-label')).toBe('Language')
})

it('an unsupported saved language keeps its Saved option and is not overwritten', async () => {
  const { bodies } = await open({ ...person, language: 'fr' })
  const saved = [...select().options].find(option => option.value === 'fr')!
  expect(saved.textContent).toBe('Saved (fr)')
  expect(saved.disabled).toBe(true)
  expect(select().value).toBe('fr')
  expect(title()).toBe('Appearance & language')
  expect(bodies).toEqual([])
})
