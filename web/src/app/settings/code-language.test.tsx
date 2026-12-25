// @vitest-environment happy-dom
import { loadTestRouter } from '@/test/load-router'
import { act } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import { savePersonAnswer, type Person } from '@/api/person'
import { answers, noProjectTurns } from '@/test/fake-daemon'
import { until } from '@/test/test-app'
import { codeMessages } from './code-messages'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/core', () => ({ invoke }))

const person = (language: 'en' | 'ar'): Person => ({ name: 'Mohammed', aylul_calls_me: 'Abu Taha', language, theme: 'system', updated_at: null })
const gopls = { id: 'gopls', added: false, wanted: true, extensions: ['.go'], state: { state: 'failed', error: 'spawn gopls ENOENT' }, install: null }
const rust = { id: 'rust-analyzer', added: false, wanted: false, extensions: ['.rs'], state: { state: 'not_installed' }, install: null }
const usage = {
  by_provider: [{ provider_slug: 'work', provider_name: 'MiniMax', label: 'Work', requests: 3, unreported: 0, tokens_in: 600, tokens_out: 400, cost: 1.5, currency: 'USD' }],
  by_model: [{ model: 'm1', provider_slug: 'work', requests: 2, unreported: 0, tokens_in: 100, tokens_out: 10 }],
  project_turns: noProjectTurns,
}
let unmount: (() => void) | null = null
afterEach(() => {
  unmount?.(); unmount = null; vi.unstubAllGlobals()
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__
})

async function open(saved: Person, url: string) {
  const routes: Record<string, unknown> = {
    ...answers({ person: saved }),
    'GET /api/projects/p1/code/servers': [gopls, rust],
    'GET /api/aylul/usage': usage,
  }
  vi.stubGlobal('fetch', async (request: Request) => {
    const answer = routes[`${request.method} ${new URL(request.url).pathname}`]
    if (answer === undefined) return new Response('no such route', { status: 404 })
    return Response.json(answer)
  })
  window.history.replaceState(null, '', url)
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
const title = () => document.querySelector('[data-slot="dialog-title"]')?.textContent

it('shows Code in Arabic with names and commands left-to-right', async () => {
  await open(person('ar'), '/projects/p1/new?settings=code')
  await until(() => document.querySelector('button[aria-label="خوادم اللغات"]') !== null)
  act(() => document.querySelector<HTMLButtonElement>('button[aria-label="خوادم اللغات"]')!.click())
  expect(text()).toContain('فشل')
  expect(text()).toContain('لغة أخرى واحدة')
  expect(text()).not.toContain('Language servers')
  expect([...document.querySelectorAll('bdi[dir="ltr"]')].some(node => node.textContent === 'Go')).toBe(true)
  expect(text()).toContain('spawn gopls ENOENT')
  expect([...document.querySelectorAll('bdi[dir="ltr"]')].some(node => node.textContent === 'spawn gopls ENOENT')).toBe(true)
  expect(document.querySelector('button[aria-label="تشغيل Go"]')).not.toBeNull()
  expect(document.querySelector('nav button[aria-current="page"]')!.textContent).toBe('الفهرس وخوادم اللغة')
  expect(document.querySelector('nav[aria-label="أقسام الإعدادات"]')!.className).toContain('border-e')
  expect(document.querySelector('nav[aria-label="أقسام الإعدادات"]')!.className).not.toContain('border-r')
})

it('shows Usage in Arabic with money and counts unchanged', async () => {
  await open(person('ar'), '/?settings=usage')
  await until(() => document.querySelector('table') !== null)
  expect(document.querySelector('select[aria-label="الفترة"]')).not.toBeNull()
  expect(text()).toContain('آخر 7 أيام')
  expect(text()).toContain('حسب المزوّد')
  expect(text()).not.toContain('By provider')
  expect(document.querySelector('[data-usage-cost] bdi[dir="ltr"]')!.textContent).toBe('1.5 USD')
  expect(document.querySelector('[role="meter"]')!.getAttribute('aria-valuetext')).toBe('1000 رمز')
  expect(document.querySelector('nav button[aria-current="page"]')!.textContent).toBe('الاستخدام')
})

it('keeps Code and Usage in English unchanged', async () => {
  await open(person('en'), '/?settings=usage')
  await until(() => document.querySelector('table') !== null)
  expect(document.querySelector('select[aria-label="Period"]')).not.toBeNull()
  expect(text()).toContain('Last 7 days')
  expect(text()).toContain('Tokens include only reported usage.')
  expect(document.querySelector('[role="meter"]')!.getAttribute('aria-valuetext')).toBe('1000 tokens')
  expect(document.querySelector('nav button[aria-current="page"]')!.textContent).toBe('Usage')
  expect(title()).toBe('Usage')
})

it('shows the native preferences in Arabic', async () => {
  Object.assign(window, { __TAURI_INTERNALS__: {} })
  invoke.mockReset().mockResolvedValue({ launchAtLogin: false, closeToTray: true })
  await open(person('ar'), '/?settings=window')
  await until(() => document.querySelector('section[aria-label="تفضيلات سطح المكتب"]') !== null)
  await until(() => document.querySelector('input[role="switch"][aria-label="تشغيل AYLUL مع بدء Windows"]') !== null)
  expect(text()).toContain('هذا الجهاز')
  expect(document.querySelector('input[role="switch"][aria-label="إغلاق النافذة يخفيها في شريط النظام"]')).not.toBeNull()
})

it('has an Arabic title for each desktop section', () => {
  expect(codeMessages.ar.sectionCharacter).not.toBe('')
  expect(codeMessages.ar.sectionCore).not.toBe('')
  expect(codeMessages.ar.sectionCore).not.toBe(codeMessages.en.sectionCore)
})
