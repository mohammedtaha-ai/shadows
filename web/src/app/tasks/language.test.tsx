// @vitest-environment happy-dom

import { loadTestRouter } from '@/test/load-router'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import { personKeys, savePersonAnswer, type Person } from '@/api/person'
import type { CheckResult, TaskRun } from '@/api/runs'
import type { PlanProgress, ProjectStateView } from '@/api/project-state'
import { answers, entryReadFallback } from '@/test/fake-daemon'
import { FakeSource } from '@/test/fake-event-source'
import { type Answer, until } from '@/test/test-app'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

interface Page { container: HTMLElement; text(): string; button(name: string): HTMLButtonElement | undefined }
let unmount: (() => void) | undefined
afterEach(() => { unmount?.(); unmount = undefined; vi.unstubAllGlobals(); vi.resetModules() })

const person = (language: string): Person => ({ name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null })

/** Mounts the real routes under the real i18n provider over a saved person, against a faked daemon. */
async function startApp(url: string, routes: Record<string, Answer>): Promise<Page> {
  vi.stubGlobal('EventSource', FakeSource)
  vi.stubGlobal('fetch', async (request: Request) => {
    const answer = routes[`${request.method} ${new URL(request.url).pathname}`]
    if (answer === undefined) return await entryReadFallback(request, routes) ?? new Response('no such route', { status: 404 })
    return typeof answer === 'function' ? (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
  })
  window.history.replaceState(null, '', url)
  const { MotionGlobalConfig } = await import('motion/react')
  MotionGlobalConfig.skipAnimations = true
  const { I18nProvider } = await import('@/i18n')
  const router = await loadTestRouter()
  const { RouterProvider } = await import('@tanstack/react-router')
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const saved = (routes['GET /api/me'] as (() => Response) | undefined)?.() ?? undefined
  if (saved !== undefined) await savePersonAnswer(client, await saved.json() as Person)
  expect(client.getQueryData(personKeys.record())).toBeDefined()
  const container = document.createElement('div'); document.body.append(container)
  const root = createRoot(container)
  unmount = () => { act(() => root.unmount()); container.remove() }
  await act(async () => {
    root.render(<QueryClientProvider client={client}><I18nProvider><RouterProvider router={router} /></I18nProvider></QueryClientProvider>)
  })
  await act(async () => { await router.load() })
  return {
    container,
    text: () => document.body.textContent,
    button: name => [...document.querySelectorAll('button')].find(b => b.textContent.trim() === name || b.getAttribute('aria-label') === name),
  }
}

const check: CheckResult = {
  for_task: 1, id: 'build', by_shadows: false, run: ['go', 'test', './...'], folder: 'web',
  reported: 'passed', reported_note: null, outcome: 'timed_out', matches: false, exit_code: 2,
  proved_nothing: false, checked_commit: 'same', basis: null, witness: null,
  head_before: '123abcd89', head_after: '123abcd89', output: 'ok  pkg 0.1s', truncated: false,
  started_at: '2026-12-07T10:00:00Z', finished_at: '2026-12-07T10:01:00Z',
}

/** The task page of a committed attempt, with one check row, in the given language. */
async function openTask(language: string, tab: string) {
  const routes = answers({ person: person(language), attempts: [{
    id: 'a1', project_id: 'p1', workflow_id: 'w1', version: 1, task: 1, number: 1,
    thread_id: 't1', harness: 'claude-code', model: 'fake-large', state: 'committed',
  }] })
  routes['GET /api/attempts/a1/checks'] = () => Response.json({
    confirmation: { state: 'not_passed', waiting_for: null, head: '123abcd89' }, checks: [check],
  })
  const a = await startApp('/projects/p1/workflows/w1/versions/1/tasks/1', routes)
  await until(() => a.button(tab) !== undefined)
  await act(async () => a.button(tab)?.click())
  return a
}

it('shows the task page, a check row and its status in Arabic, with identifiers left to right', async () => {
  const a = await openTask('ar', 'التقرير')
  await until(() => a.text().includes('المؤكَّد: انتهت المهلة'))
  expect(a.text()).toContain('المُبلَّغ عنه: نجح')
  expect(a.text()).toContain('عدم تطابق')
  expect(a.text()).toContain('رمز الخروج: 2')
  expect(a.text()).toContain('لم تنجح عند 123abcd')
  expect(a.text()).toContain('الفحوص')
  expect(a.text()).toContain('المحاولة 1')
  expect(a.button('إظهار مخرجات T1 build')).toBeDefined()
  expect(a.text()).not.toContain('Confirmed:')
  const row = [...a.container.querySelectorAll('li')].find(item => item.textContent.includes('go test'))!
  expect(row.querySelector('h4')?.getAttribute('dir')).toBe('ltr')
  expect(row.querySelector('h4')?.textContent).toBe('T1 · build')
  expect([...row.querySelectorAll('p')].find(p => p.textContent === 'go test ./...')?.getAttribute('dir')).toBe('ltr')
})

it('says that the task it waits for is finished and not judged, in the page’s language, and leads there', async () => {
  const run: TaskRun = {
    task: 1, author_waiting: false, confirmation: null, done: false, done_at: null, done_by: null, stands_over: null,
    no_longer_holds: false, done_reason: null, latest: null, needs: [], set_aside: null,
    start: { clash: [], allowed: false, code: 'overlap', reason: 'T2 is finished and its result waits to be judged',
      held_by: { workflow_id: 'w1', version: 1, task: 2, why: 'unjudged' } } as TaskRun['start'],
    executor: { harness: 'claude-code', model: 'fake-large', effort: 'high', chosen_at: 'now', chosen_by: 'planner' },
  }
  const a = await startApp('/projects/p1/workflows/w1/versions/1/tasks/1', answers({ person: person('ar'), taskRun: run }))
  await until(() => a.text().includes('اكتملت المهمة T2 وتنتظر المراجعة'))
  expect(a.text()).not.toContain('T2 is finished')
  expect(a.text()).not.toContain('تعمل الآن')
  const way = [...a.container.querySelectorAll('a')].find(link => link.textContent === 'افتح T2')
  expect(way?.getAttribute('href')).toBe('/projects/p1/workflows/w1/versions/1/tasks/2')
})

it('keeps every text and accessible name of the same page unchanged in English', async () => {
  const a = await openTask('en', 'Report')
  await until(() => a.text().includes('Confirmed: timed out'))
  expect(a.text()).toContain('Reported: passed')
  expect(a.text()).toContain('Mismatch')
  expect(a.text()).toContain('Exit code: 2')
  expect(a.text()).toContain('Did not pass at 123abcd')
  expect(a.text()).toContain('Folder: web')
  expect(a.button('Show output for T1 build')).toBeDefined()
  await act(async () => a.button('Show output for T1 build')?.click())
  expect(document.querySelector('pre[aria-label="Check output"]')?.textContent).toBe('ok  pkg 0.1s')
})

const plan = (over: Partial<PlanProgress> = {}): PlanProgress => ({
  plan_id: 'plan1', title: 'Login plan', version: 1, workflow_id: 'w1', draft: null,
  tasks: { total: 4, done: 1, started: 2, not_started: 1 }, ...over,
})
const state: ProjectStateView = {
  project_id: 'p1', stage: 'plans', map_revision: 5, missing: [],
  parts: [{
    part_id: 'web', title: 'Web client', kind: null, parent: null,
    elements: { planned: 1, built: 2, gap: 3, unchecked: 4 }, plans: [plan()], plans_more: 0,
  }],
  parts_more: 0, unassigned: [], unassigned_more: 0, gaps: [], gaps_more: 0,
}

async function openState(language: string) {
  const a = await startApp('/projects/p1/state', {
    ...answers({ person: person(language) }), 'GET /api/projects/p1/state': () => Response.json(state),
  })
  await until(() => a.container.querySelector('[data-state-part="web"]') !== null)
  return a
}

it('shows the project state in Arabic and leaves the plan title as the person wrote it', async () => {
  const a = await openState('ar')
  const web = a.container.querySelector('[data-state-part="web"]')!
  expect(a.container.querySelector('main h1')?.textContent).toBe('الحالة')
  expect(a.text()).toContain('مراجعة الخريطة 5')
  expect(web.textContent).toContain('بلا نوع')
  expect(web.textContent).toContain('1 مخطَّط · 2 مبني · 3 فجوة · 4 غير مفحوص')
  expect(web.textContent).toContain('اكتمل 1 من 4 · بدأ 2 · لم يبدأ 1')
  expect(web.querySelector('a[href="/projects/p1/workflows/w1"]')?.textContent).toBe('Login plan')
  expect(a.container.querySelector('#app-sidebar a[aria-current="page"][href="/projects/p1/state?view=state"]')?.textContent).toBe('الحالة')
  expect(a.text()).not.toContain('Map revision')
})

it('keeps the project state wording unchanged in English', async () => {
  const a = await openState('en')
  const web = a.container.querySelector('[data-state-part="web"]')!
  expect(a.container.querySelector('main h1')?.textContent).toBe('State')
  expect(a.text()).toContain('Map revision 5')
  expect(web.textContent).toContain('No kind')
  expect(web.textContent).toContain('1 planned · 2 built · 3 gap · 4 unchecked')
  expect(web.textContent).toContain('1 of 4 done · 2 started · 1 not started')
  expect(a.container.querySelector('#app-sidebar a[aria-current="page"][href="/projects/p1/state?view=state"]')?.textContent).toBe('State')
})
