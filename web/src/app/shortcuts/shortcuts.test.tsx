// @vitest-environment happy-dom
//
// The keys over the real app: going round what waits in the order of the day, and staying quiet wherever
// a person writes or a dialog holds the keyboard.
import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import { projectFixture, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { at, lost, reading, secondsAgo, stands, stopped, waits, works } from '@/test/standing-fixtures'
import { startApp, typeInto, until, type TestApp } from '@/test/test-app'

const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
const asks = (thread_id: string, since: number, request_id = `r-${thread_id}`) =>
  waits('permission', `Ask ${thread_id}`, { since: secondsAgo(since), at: at({ request_id, thread_id }) })

let app: TestApp | null = null
let standing: ReturnType<typeof reading>
afterEach(() => { app?.unmount(); app = null; localStorage.clear() })

async function open(url: string, projects: Parameters<typeof reading>[0]) {
  standing = reading(projects)
  app = await startApp(url, {
    ...answers(),
    'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p1/threads': ['t1', 't2', 't3'].map(id => ({ ...threadFixture, id, title: id })),
    'GET /api/projects/p2/threads': [], 'GET /api/projects/p2/workflows': [],
    'GET /api/standing': () => Response.json(standing),
  })
  await until(() => app!.calls.includes('GET /api/standing'))
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
}

/** What an Arabic keyboard sends: the key's place with the letter written on it there. */
function key(init: KeyboardEventInit, target: EventTarget = document.activeElement ?? document.body) {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init })
  act(() => { target.dispatchEvent(event) })
  return event
}
const next = (target?: EventTarget) => key({ altKey: true, code: 'KeyN', key: 'ى' }, target)
const today = (target?: EventTarget) => key({ altKey: true, code: 'KeyY', key: 'غ' }, target)
const question = (target?: EventTarget) => key({ shiftKey: true, code: 'Slash', key: '؟' }, target)
const goesTo = (path: string) => until(() => app!.path() === path)
const list = () => document.querySelector('[role="dialog"]')

describe('the next thing that waits', () => {
  it('goes round in the order of the day, whatever the keyboard writes', async () => {
    await open('/', [stands(projectFixture, { waiting: [asks('t1', 100), asks('t2', 300), waits('plan', 'Paint', { since: secondsAgo(900), at: at({ workflow_id: 'w1', version: 1 }) })] })])
    next()
    await goesTo('/projects/p1/threads/t2')
    expect(window.location.hash).toBe('#permission-r-t2')
    next()
    await goesTo('/projects/p1/threads/t1')
    next()
    await goesTo('/projects/p1/workflows/w1')
    next()
    await goesTo('/projects/p1/threads/t2')
  })

  it('begins after the one the person is at, and takes the next in its place once that is answered', async () => {
    await open('/projects/p1/threads/t2', [stands(projectFixture, { waiting: [asks('t2', 300), asks('t1', 200), asks('t3', 100)] })])
    next()
    await goesTo('/projects/p1/threads/t1')
    standing = reading([stands(projectFixture, { waiting: [asks('t2', 300), asks('t3', 100)] })])
    const read = () => app!.calls.filter(call => call === 'GET /api/standing').length
    const before = read()
    act(() => { app!.sources.find(source => source.url.includes('/projects/p1/events'))!.caughtUp(1) })
    await until(() => read() > before)
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
    next()
    await goesTo('/projects/p1/threads/t3')
  })

  it('goes to Today, which says so, when nothing waits or that could not be read', async () => {
    await open('/', [stands(projectFixture, { unread: [lost('permissions')] })])
    next()
    await goesTo('/today')
  })
})

describe('the keys stay quiet', () => {
  it('where a person writes, and take an empty message box for not writing', async () => {
    await open('/projects/p1/threads/t2', [stands(projectFixture, { waiting: [asks('t1', 100)] })])
    const box = () => document.querySelector<HTMLTextAreaElement>('[data-composer-input] textarea')
    await until(() => box() !== null)
    typeInto(box()!, 'half a sentence')
    expect(next(box()!).defaultPrevented).toBe(false)
    expect(today(box()!).defaultPrevented).toBe(false)
    expect(app!.path()).toBe('/projects/p1/threads/t2')
    typeInto(box()!, '')
    expect(question(box()!).defaultPrevented).toBe(false)
    expect(list()).toBeNull()
    next(box()!)
    await goesTo('/projects/p1/threads/t1')
  })

  it('under a dialog, and with a key more than their own', async () => {
    await open('/projects/p1?settings=general', [stands(projectFixture, { waiting: [asks('t1', 100)] })])
    await until(() => list() !== null)
    next()
    today()
    key({ altKey: true, ctrlKey: true, code: 'KeyN', key: 'n' })
    expect(app!.path()).toBe('/projects/p1')
  })
})

it('? lists every key, and Escape gives the keyboard back', async () => {
  await open('/projects', [])
  const link = document.querySelector<HTMLAnchorElement>('main a')!
  act(() => link.focus())
  question()
  await until(() => list() !== null)
  expect(list()!.textContent).toContain('Go to the next thing that waits')
  key({ key: 'Escape', code: 'Escape' })
  await until(() => list() === null)
  await until(() => document.activeElement === link)
})

it('the palette offers the same keys, and a project by name with how it stands', async () => {
  await open('/projects', [
    stands(projectFixture, { working: [works('Paint')] }),
    stands(second, { waiting: [asks('t9', 100)], stopped: [stopped('other', 'Build')] }),
  ])
  key({ ctrlKey: true, code: 'KeyK', key: 'k' })
  const input = () => document.querySelector<HTMLInputElement>('[role="dialog"] input')
  await until(() => input() !== null)
  const row = (text: string) => [...document.querySelectorAll('[cmdk-item]')].find(item => item.textContent?.startsWith(text))
  expect(row('Go to the next thing that waits')?.textContent).toContain('Alt+N')
  typeInto(input()!, 'second')
  await until(() => row('Second')?.textContent?.includes('Needs you') === true)
  typeInto(input()!, 'next')
  await until(() => document.querySelector('[cmdk-item][data-selected="true"]')?.textContent?.startsWith('Go to the next') === true)
  act(() => { input()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })) })
  await goesTo('/projects/p2/threads/t9')
})
