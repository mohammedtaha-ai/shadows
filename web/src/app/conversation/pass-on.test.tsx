// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { agentEntry, completedOperation, fakeChoices, projectFixture, threadFixture, userEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, dialogButton, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => { open?.unmount(); open = null; localStorage.clear() })

const chat = { ...threadFixture, harness: 'aylul', profile: 'aylul' }
const planner = (id: string, projectId: string, title: string) => ({ ...threadFixture, id, project_id: projectId, title })
const reply = agentEntry('a1', 'Please move the clinic to Sunday.')
/** An AYLUL conversation whose agent may read the clinic, and had read the bakery too. */
const page = (over: Record<string, Answer> = {}) => startApp('/projects/p1/threads/t1', {
  ...answers({ entries: [userEntry('u1', 'hi'), reply], operations: [completedOperation(null)] }),
  'GET /api/projects': [{ ...projectFixture, assistant: true }, { ...projectFixture, id: 'p2', name: 'Clinic' }, { ...projectFixture, id: 'p3', name: 'Bakery' }],
  'GET /api/projects/p1/threads': [chat],
  'GET /api/projects/p2/threads': [planner('t2', 'p2', 'Clinic days'), planner('t9', 'p2', 'Older')],
  'GET /api/threads/t1': chat,
  'GET /api/aylul/agents': { project_id: 'p1', agents: [{ slug: 'aylul', name: 'AYLUL', provider: 'x', default_model: 'fake-large', deleted: false }] },
  'GET /api/aylul/agents/aylul/projects': (request: Request) => Response.json({ project_ids: ['p2'], revision: 1,
    ...(new URL(request.url).searchParams.get('reply') === reply.id ? { drawn_on: ['p2', 'p3'] } : {}) }),
  'POST /api/threads/t2/session': fakeChoices,
  'POST /api/threads/t2/queue': { status: 'started', operation_id: 'op9' },
  ...over,
})
const words = () => document.querySelector<HTMLTextAreaElement>('[role=dialog] textarea')
const openForm = async (app: TestApp) => {
  await until(() => app.button('Pass to a Planner') !== undefined)
  act(() => app.button('Pass to a Planner')!.click())
  await until(() => words() !== null && dialogButton('Send')?.disabled === false)
}
const sent = (app: TestApp) => app.calls.filter(call => call === 'POST /api/threads/t2/queue').length

it('sends the words as the person left them, and names the other project they may draw on first', async () => {
  const app = (open = await page())
  await openForm(app)
  expect(words()!.value).toBe(reply.body)
  expect(document.querySelector('[role=dialog]')!.textContent).toContain('may also draw on: Bakery')
  expect(sent(app)).toBe(0)
  act(() => typeInto(words()!, 'Move the clinic to Monday.'))
  await act(async () => dialogButton('Send')!.click())
  await until(() => app.text().includes('The Planner has begun'))
  expect(app.bodies).toContainEqual(expect.objectContaining({ prompt: 'Move the clinic to Monday.', passed_from: 'a1', ...fakeChoices.current }))
  expect(document.querySelector('[role=dialog] a')?.getAttribute('href')).toBe('/projects/p2/threads/t2')
})

it('keeps changed words when the form is closed, and sends the same message again after a lost answer', async () => {
  const ids: string[] = []
  const app = (open = await page({ 'POST /api/threads/t2/queue': async (request: Request) => {
    ids.push((await request.json() as { command_id: string }).command_id)
    if (ids.length === 1) throw new TypeError('the answer was lost')
    return Response.json({ status: 'started', operation_id: 'op9' })
  } }))
  await openForm(app)
  act(() => typeInto(words()!, 'Monday, please.'))
  act(() => dialogButton('Cancel')!.click())
  await until(() => words() === null)
  await openForm(app)
  expect(words()!.value).toBe('Monday, please.')
  await act(async () => dialogButton('Send')!.click())
  await until(() => ids.length === 1 && dialogButton('Send')?.disabled === false)
  await act(async () => dialogButton('Send')!.click())
  await until(() => app.text().includes('The Planner has begun'))
  expect(ids[1]).toBe(ids[0])
})

it('is not offered while the agent may read no project', async () => {
  const app = (open = await page({ 'GET /api/aylul/agents/aylul/projects': { project_ids: [], revision: 0 } }))
  await until(() => app.text().includes(reply.body) && app.calls.includes('GET /api/aylul/agents/aylul/projects'))
  expect(app.button('Pass to a Planner')).toBeUndefined()
})

it('nothing can be sent while where the words may go is not known', async () => {
  const app = (open = await page({ 'GET /api/aylul/agents/aylul/projects': (request: Request) =>
    new URL(request.url).searchParams.has('reply')
      ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'storage is unavailable' }, { status: 400 })
      : Response.json({ project_ids: ['p2'], revision: 1 }) }))
  await until(() => app.button('Pass to a Planner') !== undefined)
  act(() => app.button('Pass to a Planner')!.click())
  await until(() => app.text().includes('storage is unavailable'))
  expect(dialogButton('Send')!.disabled).toBe(true)
})

it('a passed message is the person’s own in the Planner’s conversation, with the way back', async () => {
  const card = { kind: 'passed_on', agent: 'aylul', project_id: 'home', thread_id: 't7', ordinal: 4 }
  const app = (open = await startApp('/projects/p1/threads/t1', { ...answers({ entries: [{ ...userEntry('u1', 'Move it to Monday.'), card }] }),
    'GET /api/threads/t1/queue': [{ id: 'q1', thread_id: 't1', position: 1, prompt: 'And the bakery.', attachments: [], model: 'm', mode: 'auto',
      effort: null, focus: null, plan: null, last_error: null, created_at: 'now', notice: { executor: null, card, person: true } }],
    'GET /api/aylul/agents': { project_id: 'home', agents: [{ slug: 'aylul', name: 'Noor', provider: 'x', default_model: 'm', deleted: false }] } }))
  await until(() => app.text().includes('And the bakery.') && app.text().split('From your conversation with Noor').length === 3)
  const back = [...document.querySelectorAll('a')].filter(link => link.textContent?.startsWith('From your conversation'))
  expect(back.map(link => link.getAttribute('href'))).toEqual(['/projects/home/threads/t7#entry-4', '/projects/home/threads/t7#entry-4'])
  // One that waits is theirs to take out again.
  expect(app.button('Remove')).toBeDefined()
})
