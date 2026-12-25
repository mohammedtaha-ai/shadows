// @vitest-environment happy-dom
import { loadTestRouter } from '@/test/load-router'
import { act } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import { savePersonAnswer, type Person } from '@/api/person'
import { answers } from '@/test/fake-daemon'
import { typeInto, until } from '@/test/test-app'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const person = (language: 'en' | 'ar'): Person => ({ name: 'Mohammed', aylul_calls_me: 'Abu Taha', language, theme: 'system', updated_at: null })
const provider = { slug: 'fixture-provider', name: 'Test', base_url: 'https://example.com', models: [{ id: 'fake-large', context_window: 200000 }], key_set: true, created_at: 'now', updated_at: 'now' }
const agent = { slug: 'aylul', name: 'AYLUL', provider: 'fixture-provider', default_model: 'fake-large', deleted: false, created_at: 'now', updated_at: 'now' }
let unmount: (() => void) | null = null
afterEach(() => { unmount?.(); unmount = null; vi.unstubAllGlobals() })

/** Mounts the real routes under the real provider over a saved person. */
async function open(section: string, saved: Person) {
  const routes: Record<string, unknown> = {
    ...answers({ person: saved }),
    'GET /api/aylul/providers': [provider],
    'GET /api/aylul/agents': { project_id: 'p1', agents: [agent] },
  }
  vi.stubGlobal('fetch', async (request: Request) => {
    const answer = routes[`${request.method} ${new URL(request.url).pathname}`]
    if (answer === undefined) return new Response('no such route', { status: 404 })
    return typeof answer === 'function' ? (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
  })
  window.history.replaceState(null, '', `/?settings=${section}`)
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
  return client
}
const text = () => document.body.textContent ?? ''
const input = (name: string) => document.querySelector<HTMLInputElement>(`input[aria-label="${name}"]`)

it('shows the person card in Arabic with the saved names unchanged', async () => {
  await open('account', person('ar'))
  await until(() => input('اسمك') !== null && !input('اسمك')!.disabled)
  expect(input('اسمك')!.value).toBe('Mohammed')
  expect(input('ما يناديك به AYLUL')!.value).toBe('Abu Taha')
  expect(document.querySelector('form')!.getAttribute('aria-label')).toBe('أنت')
  expect(text()).toContain('حفظ')
  expect(text()).not.toContain('Your name')
})

it('shows the validation message in Arabic and English', async () => {
  for (const [language, label, message] of [['ar', 'اسمك', 'الحد الأقصى 64 حرفًا.'], ['en', 'Your name', 'At most 64 characters.']] as const) {
    await open('account', person(language))
    await until(() => input(label) !== null && !input(label)!.disabled)
    typeInto(input(label)!, 'x'.repeat(65))
    act(() => { document.querySelector('form')!.requestSubmit() })
    await until(() => text().includes(message))
    unmount?.(); unmount = null
  }
})

it('keeps text typed in the person card when the language switches', async () => {
  const client = await open('account', person('en'))
  await until(() => input('Your name') !== null && !input('Your name')!.disabled)
  typeInto(input('Your name')!, 'Draft name')
  await act(async () => { await savePersonAnswer(client, person('ar')) })
  await until(() => input('اسمك') !== null)
  expect(input('اسمك')!.value).toBe('Draft name')
})

it('shows Providers in Arabic with the provider name unchanged', async () => {
  await open('providers', person('ar'))
  await until(() => text().includes('Test'))
  expect(text()).toContain('إضافة مزوّد')
  expect(text()).toContain('نموذج واحد')
  expect(text()).toContain('متصل')
  expect(document.querySelector('ul[aria-label="المزوّدون المحفوظون"]')).not.toBeNull()
  expect(text()).not.toContain('Add provider')
})

it('shows Agents in Arabic with the agent and model unchanged', async () => {
  await open('agents', person('ar'))
  await until(() => text().includes('fake-large'))
  expect(text()).toContain('وكيل جديد')
  expect(text()).toContain('AYLUL')
  expect(document.querySelector('ul[aria-label="الوكلاء المحفوظون"]')).not.toBeNull()
})

it('points the way back to the right in Arabic, and keeps an English name in its own direction', async () => {
  // A name of its own direction does not pull the Arabic around it out of order.
  const isolated = (name: string) => [...document.querySelectorAll('li bdi')].some(part => part.textContent === name)
  const back = () => document.querySelector('button[aria-label="رجوع"]')
  await open('providers', person('ar'))
  await until(() => isolated('Test'))
  act(() => [...document.querySelectorAll('button')].find(item => item.textContent === 'إضافة مزوّد')!.click())
  await until(() => back() !== null)
  // A typed arrow always points left; the icon is turned round.
  expect(back()!.textContent).toBe('')
  expect(back()!.querySelector('svg')!.getAttribute('class')).toContain('rtl:-scale-x-100')
  unmount?.(); unmount = null
  await open('agents', person('ar'))
  await until(() => isolated('AYLUL') && isolated('Test'))
  act(() => [...document.querySelectorAll('button')].find(item => item.textContent === 'وكيل جديد')!.click())
  await until(() => back() !== null)
  expect(back()!.textContent).toBe('')
  expect(back()!.querySelector('svg')!.getAttribute('class')).toContain('rtl:-scale-x-100')
})

it('lets a name go its own way while it is typed', async () => {
  await open('account', person('ar'))
  await until(() => input('اسمك') !== null)
  expect([input('اسمك')!.dir, input('ما يناديك به AYLUL')?.dir]).toEqual(['auto', 'auto'])
})

it('keeps the English text under en', async () => {
  await open('providers', person('en'))
  await until(() => text().includes('Test'))
  expect(text()).toContain('Add provider')
  expect(text()).toContain('1 model')
  expect(text()).toContain('connected')
})
