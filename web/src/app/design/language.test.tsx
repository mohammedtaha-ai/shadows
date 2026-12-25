// @vitest-environment happy-dom
import { loadTestRouter } from '@/test/load-router'
import { act } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import { savePersonAnswer, type Person } from '@/api/person'
import type { DesignElement } from '@/api/project-state'
import { waitingVision } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { FakeSource } from '@/test/fake-event-source'
import { until, type Answer } from '@/test/test-app'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const person = (language: string): Person => ({ name: 'Mohammed', aylul_calls_me: null, language, theme: 'system', updated_at: null })
let unmount: (() => void) | null = null
afterEach(() => { unmount?.(); unmount = null; vi.unstubAllGlobals(); vi.resetModules() })

async function mountIn(language: string, render: () => Promise<React.ReactNode>) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  await savePersonAnswer(client, person(language))
  const host = document.createElement('div'); document.body.append(host)
  const root: Root = createRoot(host)
  unmount = () => { act(() => root.unmount()); host.remove() }
  const node = await render()
  // Imported after any module reset, so the provider and the screens share one context.
  const { I18nProvider } = await import('@/i18n')
  await act(async () => { root.render(<QueryClientProvider client={client}><I18nProvider>{node}</I18nProvider></QueryClientProvider>) })
  return host
}

/** Mounts the real routes under the real provider, the way the app does. */
async function open(url: string, language: string, overrides: Record<string, Answer> = {}) {
  const routes = { ...answers({ person: person(language) }), ...overrides }
  vi.stubGlobal('EventSource', FakeSource)
  vi.stubGlobal('fetch', async (request: Request) => {
    const answer = routes[`${request.method} ${new URL(request.url).pathname}`]
    if (answer === undefined) return new Response('no such route', { status: 404 })
    return typeof answer === 'function' ? (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
  })
  window.history.replaceState(null, '', url)
  const router = await loadTestRouter()
  const { RouterProvider } = await import('@tanstack/react-router')
  const host = await mountIn(language, async () => <RouterProvider router={router} />)
  await act(async () => { await router.load() })
  return host
}

const standards = {
  base: {
    version: 3,
    parts: [{ name: 'backend', owns: 'Logic', presence: 'required',
      layers: [{ id: 'domain', role: 'Business rules', required: true, may_use: [] }] }],
    rules: [{ id: 'S10', text: 'One owner object.', parts: [] }],
  },
  additions: null,
}

it('shows the standards in Arabic and keeps identifiers as they are', async () => {
  const host = await open('/projects/p1/workspace?view=standards', 'ar', { 'GET /api/projects/p1/standards': standards })
  await until(() => host.textContent!.includes('Business rules'))
  const text = host.textContent!
  expect(text).toContain('المعايير')
  expect(text).toContain('الطبقة')
  expect(text).toContain('مطلوب')
  expect(host.querySelector('[aria-label="طبقات backend"]')).not.toBeNull()
  expect(text).toContain('backend')
  expect(text).toContain('domain')
  expect(text).toContain('S10')
  expect(text).not.toContain('Project additions')
  expect(host.querySelector('table th[scope="row"]')?.textContent).toBe('domain')
})

it('shows the standards unchanged in English', async () => {
  const host = await open('/projects/p1/workspace?view=standards', 'en', { 'GET /api/projects/p1/standards': standards })
  await until(() => host.textContent!.includes('Business rules'))
  const text = host.textContent!
  expect(text).toContain('Standards')
  expect(text).toContain('Project additions')
  expect(host.querySelector('[aria-label="backend layers"]')).not.toBeNull()
  expect(text).not.toContain('المعايير')
})

it('shows the waiting page, its actions and accessible names in Arabic', async () => {
  const waiting = { 'GET /api/projects/p1/waiting': { items: [waitingVision], answered: [] } }
  const host = await open('/projects/p1/waiting', 'ar', waiting)
  await until(() => host.textContent!.includes('Ship the terminal tool'))
  expect(host.querySelector('h1')?.textContent).toBe('اقتراحات تنتظرك')
  const buttons = [...host.querySelectorAll('button')].map(button => button.textContent)
  expect(buttons).toEqual(expect.arrayContaining(['قبول', 'تخطٍّ', 'رفض']))
  expect(host.querySelector('section[aria-label="الاقتراح الحالي"]')).not.toBeNull()
  expect(host.textContent).not.toContain('Accept')
})

it('shows the waiting page unchanged in English', async () => {
  const waiting = { 'GET /api/projects/p1/waiting': { items: [waitingVision], answered: [] } }
  const host = await open('/projects/p1/waiting', 'en', waiting)
  await until(() => host.textContent!.includes('Ship the terminal tool'))
  expect(host.querySelector('h1')?.textContent).toBe('Proposals waiting for you')
  const buttons = [...host.querySelectorAll('button')].map(button => button.textContent)
  expect(buttons).toEqual(expect.arrayContaining(['Accept', 'Skip', 'Decline']))
  expect(host.querySelector('section[aria-label="Current proposal"]')).not.toBeNull()
})

it('shows the workspace sections and the mockup list in Arabic', async () => {
  const host = await open('/projects/p1/workspace?view=plans', 'ar')
  await until(() => host.querySelector('main h1')?.textContent === 'كل الخطط')
  expect(host.querySelector('main')?.textContent).toContain('كل خطة في أحدث إصداراتها')
  // The sections are the open project's page groups, beside its conversations.
  const groups = [...host.querySelectorAll('#app-sidebar button')].map(button => button.textContent)
  expect(groups).toEqual(expect.arrayContaining(['التحليل والتصميم', 'الخطة']))
})

const table = {
  deleted: true,
  content: {
    kind: 'table', name: 'users', purpose: 'Who signs in.',
    columns: [{ name: 'id', type_name: 'uuid', meaning: 'Identity', primary_key: true, references: null },
      { name: 'org_id', type_name: 'uuid', meaning: 'Owner', primary_key: false, references: { table: 'orgs', column: 'id' } }],
  },
} as unknown as DesignElement
const screen = {
  deleted: false,
  content: { kind: 'screen', name: 'home', purpose: 'Start.', route: '/home', leads_to: [{ screen: 'login', when: 'signed out' }] },
} as unknown as DesignElement

async function elements() {
  const { ElementContent } = await import('../element-content')
  return <><ElementContent element={table} /><ElementContent element={screen} /></>
}

it('shows element content in Arabic with names, types and routes left to right', async () => {
  const host = await mountIn('ar', elements)
  const text = host.textContent!
  expect(text).toContain('حُذف في هذا الإصدار')
  expect(host.querySelector('table')?.getAttribute('aria-label')).toBe('أعمدة users')
  expect([...host.querySelectorAll('th')].map(th => th.textContent)).toEqual(['الاسم', 'النوع', 'المعنى', 'المفتاح', 'المراجع'])
  expect(text).toContain('مفتاح أساسي')
  const names = [...host.querySelectorAll('td.font-mono')]
  expect(names.map(cell => cell.textContent)).toEqual(['id', 'uuid', 'org_id', 'uuid'])
  expect(names.every(cell => cell.getAttribute('dir') === 'ltr')).toBe(true)
  expect(text).toContain('→ orgs.id')
  expect(host.querySelector('ul')?.getAttribute('aria-label')).toBe('يؤدي إلى')
  expect(host.querySelector('bdi[dir="ltr"]')?.textContent).toBe('/home')
  // Each given name stands apart, so the page's sentence keeps its own direction around it.
  expect(text).toContain('\u2068login\u2069 عندما \u2068signed out\u2069')
})

it('shows element content unchanged in English', async () => {
  const host = await mountIn('en', elements)
  const text = host.textContent!
  expect(text).toContain('Deleted in this revision')
  expect(host.querySelector('table')?.getAttribute('aria-label')).toBe('users columns')
  expect([...host.querySelectorAll('th')].map(th => th.textContent)).toEqual(['Name', 'Type', 'Meaning', 'Key', 'References'])
  expect(text).toContain('primary key')
  expect(text).toContain('Route: /home')
  expect(text.replace(/[\u2068\u2069]/g, '')).toContain('login when signed out')
  expect(host.querySelector('ul')?.getAttribute('aria-label')).toBe('Leads to')
})
