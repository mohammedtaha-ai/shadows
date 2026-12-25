// @vitest-environment happy-dom

// Loaded first: test-app resets the module registry once, and every module this file
// imports after it must come from the same fresh registry to share one i18n context.
import { loadTestRouter } from '@/test/load-router'
import { until } from '@/test/test-app'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, type ReactNode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { savePersonAnswer, type Person } from '@/api/person'
import { I18nProvider } from '@/i18n'
import { claudeHarness, codexHarness, heldProject, projectFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { FakeSource } from '@/test/fake-event-source'
import { ConfirmPanel } from '../confirm-panel'
import { CopyButton } from '../copy-button'
import { ErrorLine } from '../error-line'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const PAGE = '/projects/p1/settings?section=general'
const person = (language: string | null): Person => ({ name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null })

let unmount: (() => void) | null = null
afterEach(() => {
  unmount?.()
  unmount = null
  vi.unstubAllGlobals()
  document.documentElement.removeAttribute('lang')
  document.documentElement.removeAttribute('dir')
})

/** Mounts the node under the real provider over a saved person with the given language. */
async function mount(node: ReactNode, language: string | null): Promise<void> {
  unmount?.()
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } })
  await savePersonAnswer(client, person(language))
  const host = document.createElement('div')
  document.body.append(host)
  const root: Root = createRoot(host)
  unmount = () => { act(() => root.unmount()); host.remove() }
  await act(async () => {
    root.render(<QueryClientProvider client={client}><I18nProvider>{node}</I18nProvider></QueryClientProvider>)
  })
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
}

/** Mounts the real routes at the project settings page under the real provider. */
async function openPage(language: string, page = PAGE, changed: Record<string, unknown> = {}): Promise<void> {
  vi.stubGlobal('EventSource', FakeSource)
  const routes = { ...answers({ person: person(language) }), ...changed }
  vi.stubGlobal('fetch', async (request: Request) => {
    const answer = routes[`${request.method} ${new URL(request.url).pathname}`]
    if (answer === undefined) return new Response('no such route', { status: 404 })
    return typeof answer === 'function' ? (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
  })
  window.history.replaceState(null, '', page)
  const { I18nProvider: Provider } = await import('@/i18n')
  const router = await loadTestRouter()
  const { RouterProvider } = await import('@tanstack/react-router')
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  await savePersonAnswer(client, person(language))
  const host = document.createElement('div')
  document.body.append(host)
  const root: Root = createRoot(host)
  unmount = () => { act(() => root.unmount()); host.remove() }
  await act(async () => {
    root.render(<QueryClientProvider client={client}><Provider><RouterProvider router={router} /></Provider></QueryClientProvider>)
  })
  await act(async () => { await router.load() })
}
const text = () => document.body.textContent ?? ''

describe('project settings language', () => {
  it('shows the page, its navigation and the removal line in Arabic', async () => {
    await openPage('ar')
    await until(() => text().includes('إعدادات المشروع'))
    expect(document.querySelector('nav[aria-label="أقسام إعدادات المشروع"]')).not.toBeNull()
    await until(() => text().includes('يحتوي هذا المشروع على محادثة واحدة. احذفها من الشريط الجانبي أولًا.'))
    expect(document.documentElement.dir).toBe('rtl')
  })

  it.each([['full', projectFixture], ['focused', heldProject]])('names and explains the agents’ tools switch in Arabic when they are %s', async (tools, saved) => {
    const label = 'يحتفظ الوكلاء بكل ما يأتي مع سطر أوامرهم'
    const toggle = () => document.querySelector<HTMLInputElement>(`input[role="switch"][aria-label="${label}"]`)
    await openPage('ar', '/projects/p1/settings?section=agents', { 'GET /api/projects': [saved] })
    await until(() => toggle() !== null)
    expect(toggle()!.checked).toBe(tools === 'full')
    const shown = toggle()!.closest('.surface-panel')!.textContent!
    expect(shown.length).toBeGreaterThan(label.length)
    // Product and protocol names stay as they are; nothing else is in Latin letters.
    expect(shown.replace(/Claude Code|Codex|Shadows|MCP/g, '')).not.toMatch(/[A-Za-z]/)
  })

  it('keeps the English names and reasons inside an Arabic line in their own direction', async () => {
    const isolated = () => [...document.querySelectorAll('main bdi')].map(part => part.textContent)
    const undecided = { ...codexHarness, kind: 'next-cli', label: 'Next CLI (beta)', modes: [], initial_mode: null }
    await openPage('ar', '/projects/p1/settings?section=modes', { 'GET /api/harnesses': [claudeHarness, undecided] })
    await until(() => text().includes('تُحدَّد الأوضاع عند تفعيل Next CLI (beta).'))
    // Once over the list, once inside the sentence.
    expect(isolated().filter(name => name === 'Next CLI (beta)')).toHaveLength(2)
    unmount?.(); unmount = null

    const reason = 'Needs a newer CLI.'
    const rule = { role: 'planner', scope: 'blocked', enabled: false, applies: 'next_open', effective: 'excluded', reason,
      item: { key: 'a', name: 'Item a', kind: 'plugin', marketplace: 'my-market', revision: 'r1', scope: 'user', availability: 'ready', installed: true, description: '' } }
    await openPage('ar', '/projects/p1/settings', {
      'GET /api/projects': [heldProject],
      'GET /api/projects/p1/native-access/claude-code': { project_id: 'p1', profile_id: 'profile-a', cli: 'claude-code', revision: 1, complete: true, saved: [], rules: [rule] },
    })
    await until(() => text().includes(reason))
    expect(isolated()).toEqual(expect.arrayContaining(['my-market', reason]))
  })

  it('keeps every English text and accessible name under en', async () => {
    await openPage('en')
    await until(() => text().includes('Project settings'))
    expect(document.querySelector('nav[aria-label="Project settings sections"]')).not.toBeNull()
    await until(() => text().includes('This project has 1 conversation. Delete them from the sidebar first.'))
  })
})

describe('shared widgets language', () => {
  const widgets = <>
    <CopyButton text="x" size="sm" />
    <ConfirmPanel question="q" error={null} confirmLabel="ok" pending={false} onCancel={() => {}} onConfirm={() => {}}
      presentation={{ kind: 'inline', ariaLabel: 'panel', className: 'x' }} />
  </>
  const buttons = () => [...document.querySelectorAll('button')].map(button => button.textContent)

  it('names the copy and cancel buttons in Arabic', async () => {
    await mount(widgets, 'ar')
    expect(document.querySelector('button[aria-label="نسخ"]')).not.toBeNull()
    expect(buttons()).toContain('إلغاء')
  })

  it('keeps the English names under en', async () => {
    await mount(widgets, null)
    expect(document.querySelector('button[aria-label="Copy"]')).not.toBeNull()
    expect(buttons()).toContain('Cancel')
  })

  it('shows a daemon error text unchanged and left-to-right under Arabic', async () => {
    await mount(<ErrorLine error={new Error('settings.json: unexpected token at C:\\work\\a')} onRetry={() => {}} />, 'ar')
    expect(document.querySelector('bdi[dir="ltr"]')?.textContent).toBe('settings.json: unexpected token at C:\\work\\a')
    expect(document.querySelector('button')?.textContent).toBe('إعادة المحاولة')
  })
})
