// @vitest-environment happy-dom
//
// The conversation page, its turn box, tool rows, notices and composer in both
// languages, over the real routes and the real person query. What a person or the agent
// wrote, and paths and commands, stay as written; a typed draft survives a switch.

import { loadTestRouter } from '@/test/load-router'
import { act } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import { savePersonAnswer, type Person } from '@/api/person'
import type { AttemptNotice } from '@/api/runs'
import type { ThreadEntry } from '@/api/threads'
import { agentEntry, entryOfKind, toolEntry, userEntry } from '@/test/contract-fixtures'
import { BUILT_FOR } from '@/api/protocols.generated'
import { answers, entryReadFallback } from '@/test/fake-daemon'
import { FakeSource } from '@/test/fake-event-source'
import { interpolate } from '@/i18n'
import { typeInto, until } from '@/test/test-app'
import { activityMessages } from './activity-messages'
import type { ToolStep } from './activity-rows'
import { groupSummary } from './activity-text'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const person: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
let unmount: (() => void) | null = null
afterEach(() => { unmount?.(); unmount = null; vi.unstubAllGlobals(); vi.resetModules() })

/** A read or a command as a tool call with its card, so its verb is worded by the reader's language. */
const call = (id: string, kind: 'read' | 'execute', target: string): ThreadEntry => ({
  ...toolEntry(id, kind === 'read' ? `Read ${target}` : target),
  card: {
    id, tool: kind === 'read' ? 'Read' : 'Bash', kind, status: 'completed', target: kind === 'read' ? target : null,
    started_at: '2026-09-24T00:00:00Z', finished_at: '2026-09-24T00:00:02Z',
  },
})

const notice = (outcome: AttemptNotice['outcome']): ThreadEntry => ({
  ...entryOfKind('n1', 'UserMessage', 'instructions'),
  author: { kind: 'Executor', id: 'x1' },
  card: {
    workflow_id: 'w1', version: 1, task: 2, title: 'Login', attempt: 3, attempt_id: 'a3', model: 'sonnet',
    outcome, commit: null, report: null, reason: null, last_addition: false, saved_files: ['src/app/login.ts'],
  } as unknown as ThreadEntry['card'],
})

/** What a Core built with this web answers to the version check. */
const matchingCore = {
  product: 'shadows',
  core: 'test',
  protocols: Object.fromEntries(Object.entries(BUILT_FOR).map(([name, version]) => [name, [version]])),
}

const said = 'اكتب cargo build في src/main.rs'
const reply = 'Run `cargo build` in src/main.rs'

async function open(language: string, entries: ThreadEntry[]) {
  const routes = answers({ person: { ...person, language }, entries })
  vi.stubGlobal('EventSource', FakeSource)
  vi.stubGlobal('fetch', async (request: Request) => {
    const key = `${request.method} ${new URL(request.url).pathname}`
    const table = routes as Record<string, unknown>
    const answer = key in table ? table[key] : key === 'GET /api/version' ? matchingCore : undefined
    if (answer === undefined) return await entryReadFallback(request, table) ?? new Response('no such route', { status: 404 })
    return typeof answer === 'function' ? (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
  })
  window.history.replaceState(null, '', '/projects/p1/threads/t1')
  const { MotionGlobalConfig } = await import('motion/react')
  MotionGlobalConfig.skipAnimations = true
  const { I18nProvider } = await import('@/i18n')
  const router = await loadTestRouter()
  const { RouterProvider } = await import('@tanstack/react-router')
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  await savePersonAnswer(client, { ...person, language })
  const host = document.createElement('div'); document.body.append(host)
  const root: Root = createRoot(host)
  unmount = () => { act(() => root.unmount()); host.remove() }
  await act(async () => {
    root.render(<QueryClientProvider client={client}><I18nProvider><RouterProvider router={router} /></I18nProvider></QueryClientProvider>)
  })
  await act(async () => { await router.load() })
  return { client }
}

const text = () => document.body.textContent ?? ''
const byLabel = (label: string) => document.querySelector<HTMLElement>(`[aria-label="${label}"]`)
const buttonText = (name: string) => [...document.querySelectorAll('button')].find(b => b.textContent?.trim() === name)

it('shows the conversation page, the tool group and the composer in English unchanged', async () => {
  await open('en', [userEntry('u1', said), agentEntry('a1', reply), call('c1', 'read', 'a.ts'), call('c2', 'read', 'b.ts'), call('c3', 'execute', 'cargo test')])
  await until(() => buttonText('Ran 3 tools') !== undefined)
  expect(byLabel('Message')).not.toBeNull()
  expect(document.querySelector('textarea')?.getAttribute('placeholder')).toBe('Ask the Planner…')
  expect(byLabel('Side panel')).not.toBeNull()
  expect(text()).toContain(said)
  await act(async () => buttonText('Ran 3 tools')?.click())
  await until(() => text().includes('Read a.ts'))
})

it('shows the conversation page, the tool group and the composer in Arabic, with what was written unchanged', async () => {
  await open('ar', [userEntry('u1', said), agentEntry('a1', reply), call('c1', 'read', 'a.ts'), call('c2', 'read', 'b.ts'), call('c3', 'execute', 'cargo test')])
  await until(() => buttonText('شغّل 3 أدوات') !== undefined)
  expect(byLabel('الرسالة')).not.toBeNull()
  expect(document.querySelector('textarea')?.getAttribute('placeholder')).toBe('اسأل المخطِّط…')
  expect(byLabel('اللوحة الجانبية')).not.toBeNull()
  // The person's message and the agent's reply are drawn as they came.
  expect(text()).toContain(said)
  expect(text()).toContain('cargo build')
  expect(text()).toContain('src/main.rs')
  await act(async () => buttonText('شغّل 3 أدوات')?.click())
  await until(() => text().includes('a.ts'))
  // A target stays a left-to-right run inside the Arabic verb.
  expect(text()).toContain('قراءة ⁦a.ts⁩')
  expect(text()).toContain('cargo test')
  expect(document.documentElement.dir).toBe('rtl')
})

it('shows the turn box and an executor notice in Arabic with saved paths left to right', async () => {
  const tools = ['one', 'two', 'three'].map(word => toolEntry(`t-${word}`, `Read ${word}.ts`))
  await open('ar', [notice('failed'), ...tools])
  const summary = 'تلقّى إشعارًا من المنفِّذ (sonnet)، شغّل 3 أدوات'
  await until(() => buttonText(summary) !== undefined)
  await act(async () => buttonText(summary)?.click())
  await until(() => text().includes('Read one.ts'))
  expect(text()).toContain('المنفِّذ (sonnet) · T2 · المحاولة 3')
  expect(text()).toContain('فشل')
  expect(text()).toContain('الملفات المحفوظة')
  const path = [...document.querySelectorAll('li[dir="ltr"]')].find(li => li.textContent === 'src/app/login.ts')
  expect(path).toBeDefined()
})

it('says in Arabic the lines that Core itself leaves in a conversation', async () => {
  const recheck = {
    plan_id: 'pl1', cause_workflow_id: 'w1', cause_version: 1, cause_task: 0, recheck_id: 'r1', failed: [],
  } as unknown as ThreadEntry['card']
  await open('ar', [
    { ...entryOfKind('p1', 'PlanApproved', 'Plan v1 approved by the Planner at your request'), refs: [{ Workflow: 'w1' }] },
    {
      ...entryOfKind('r1', 'UserMessage', "[Shadows] As the person asked, Shadows reran the checks of the project's done tasks. No check failed. These ended well and ran no test: T1 unit."),
      author: { kind: 'Shadows', id: 'daemon' }, card: recheck,
    },
  ])
  await until(() => text().includes('اعتمد المخطِّط الخطة بطلبك · الإصدار 1'))
  await act(async () => buttonText('تلقّى إشعارًا من Shadows')?.click())
  await until(() => text().includes('T1 unit'))
  expect(text()).not.toMatch(/approved|No check failed|ran no test/)
})

it('shows the turn box and the notice in English unchanged', async () => {
  const tools = ['one', 'two', 'three'].map(word => toolEntry(`t-${word}`, `Read ${word}.ts`))
  await open('en', [notice('failed'), ...tools])
  const summary = 'Received a notice from Executor (sonnet), ran 3 tools'
  await until(() => buttonText(summary) !== undefined)
  await act(async () => buttonText(summary)?.click())
  await until(() => text().includes('Read one.ts'))
  expect(text()).toContain('Executor (sonnet) · T2 · attempt 3 failed')
  expect(text()).toContain('Saved files')
})

it('keeps a typed but unsent message when the language switches', async () => {
  const { client } = await open('en', [userEntry('u1', 'hello')])
  await until(() => byLabel('Message') !== null)
  const box = () => document.querySelector<HTMLTextAreaElement>('textarea')!
  typeInto(box(), 'مسودة draft not sent')
  await act(async () => { await savePersonAnswer(client, { ...person, language: 'ar' }) })
  await until(() => byLabel('الرسالة') !== null)
  expect(box().value).toBe('مسودة draft not sent')
  await act(async () => { await savePersonAnswer(client, { ...person, language: 'en' }) })
  await until(() => byLabel('Message') !== null)
  expect(box().value).toBe('مسودة draft not sent')
})

it('words a tool group summary in Arabic with the right number form and in English as before', () => {
  const step = (key: string, kind: ToolStep['kind'], target: string | null): ToolStep => ({
    key, callId: key, ordinal: null, tool: null, kind, title: key, sentence: null, target, lines: null,
    status: 'completed', added: null, removed: null, diff: null, error: null, startedAt: null, finishedAt: null,
  })
  const steps = [step('a', 'read', 'a.ts'), step('b', 'read', 'b.ts'), step('c', 'execute', null)]
  const ar = (key: keyof (typeof activityMessages)['ar'], values?: Record<string, string | number>) =>
    interpolate(activityMessages.ar[key], values)
  expect(groupSummary(steps)).toBe('Read 2 files, ran a command')
  expect(groupSummary(steps, ar)).toBe('قرأ ملفين، شغّل أمرًا')
})
