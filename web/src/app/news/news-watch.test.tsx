// @vitest-environment happy-dom
//
// What reaches a person outside the page, over the real app: the tab, the notifications they turn on, and
// what a screen reader hears. The browser's notifications and its locks are stood in for.
import { act } from 'react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { Person } from '@/api/person'
import type { ProjectStanding, Standing } from '@/api/standing'
import { projectFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { at, lost, reading, secondsAgo, stands, stopped, waits } from '@/test/standing-fixtures'
import { startApp, until, type TestApp } from '@/test/test-app'

const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const arabic: Person = { ...english, language: 'ar' }
const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }

const asks = (request_id: string, title: string, over = {}) =>
  waits('permission', title, { since: secondsAgo(0), at: at({ request_id, thread_id: 't1' }), ...over })
const demo = (over: Partial<ProjectStanding>) => stands(projectFixture, over)

class ShownNotification {
  static permission: NotificationPermission = 'default'
  static answer: NotificationPermission = 'granted'
  static asked = 0
  static shown: ShownNotification[] = []
  static async requestPermission() {
    ShownNotification.asked += 1
    return ShownNotification.permission = ShownNotification.answer
  }
  onclick: (() => void) | null = null
  closed = false
  readonly title: string
  readonly options: NotificationOptions
  constructor(title: string, options: NotificationOptions) {
    this.title = title
    this.options = options
    ShownNotification.shown.push(this)
  }
  close() { this.closed = true }
}

/** Names of direction marks are for the screen, not for a comparison. */
const plain = (text: string | undefined) => text?.replace(/[\u2068\u2069]/g, '')
const told = () => ShownNotification.shown.map(note => plain(note.title))

let held: string[] = []
let app: TestApp | null = null
let standing: Standing | null
let seq = 0

beforeEach(() => {
  Object.assign(ShownNotification, { permission: 'default', answer: 'granted', asked: 0, shown: [] })
  held = []
  seq = 0
  localStorage.clear()
  vi.stubGlobal('Notification', ShownNotification)
  Object.defineProperty(navigator, 'locks', {
    configurable: true,
    value: {
      request: async (name: string, _options: unknown, whileHeld: () => Promise<void>) => {
        held.push(name)
        await whileHeld()
        held.splice(held.indexOf(name), 1)
      },
      query: async () => ({ held: held.map(name => ({ name })) }),
    },
  })
})
afterEach(() => {
  app?.unmount()
  app = null
  Reflect.deleteProperty(navigator, 'locks')
  vi.restoreAllMocks()
})

async function open(projects: ProjectStanding[], { person = english, url = '/projects/p1' } = {}) {
  standing = reading(projects)
  app = await startApp(url, {
    ...answers({ person }),
    'GET /api/projects': [projectFixture, second],
    'GET /api/standing': () => standing === null
      ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'away' }, { status: 500 }) : Response.json(standing),
  }, person)
  await until(() => app!.sources.some(source => source.url.includes('/projects/p1/events')))
  return app
}

/** The projects come to stand so, and Core says that something happened. */
async function becomes(next: Standing | null) {
  standing = next
  const before = app!.calls.filter(call => call === 'GET /api/standing').length
  const source = app!.sources.findLast(one => one.url.includes('/projects/p1/events'))!
  act(() => { source.caughtUp(seq); source.durable(++seq, 'PermissionsChanged', null, {}) })
  await until(() => app!.calls.filter(call => call === 'GET /api/standing').length > before)
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })
}

const nameOf = (name: string) => document.querySelector<HTMLInputElement>(`input[role="switch"][aria-label="${name}"]`)
async function press(name: string) {
  await until(() => nameOf(name) !== null)
  await act(async () => { nameOf(name)!.click(); await new Promise(resolve => setTimeout(resolve, 10)) })
}
const turnOn = async () => { await press('Show notifications'); await until(() => nameOf('Show notifications')!.checked) }
const icon = () => document.querySelector('link[rel="icon"]')!.getAttribute('href')
const heard = () => plain(document.querySelector('[data-news]')!.textContent!)

it('the tab says how many wait, and never shows what could not be read as nothing', async () => {
  document.title = 'Shadows'
  document.head.insertAdjacentHTML('beforeend', '<link rel="icon" href="/favicon.svg">')
  await open([demo({ waiting: [asks('r1', 'Run'), asks('r2', 'Build')] })])
  await until(() => document.title === '(2) Shadows')
  const waiting = icon()
  expect(waiting).not.toBe('/favicon.svg')
  await becomes(reading([demo({ waiting: [asks('r1', 'Run')], unread: [lost('questions')] })]))
  expect(document.title).toBe('(1?) Shadows')
  await becomes(reading([demo({ unread: [lost('questions')] })]))
  expect(document.title).toBe('(?) Shadows')
  expect(icon()).not.toBe(waiting)
  await becomes(reading([demo({})]))
  expect(document.title).toBe('Shadows')
  expect(icon()).toBe('/favicon.svg')
  await becomes(null)
  expect(document.title).toBe('(?) Shadows')
})

it('asks the browser only from the press, and tells what comes after it by project and kind alone', async () => {
  const focus = vi.spyOn(window, 'focus').mockImplementation(() => {})
  // Keep the original timestamps across readings, even if the clock crosses a second.
  const old = asks('r1', 'Old')
  const before = asks('r2', 'Before the press')
  await open([demo({ waiting: [old] })], { url: '/projects/p1?settings=notifications' })
  await becomes(reading([demo({ waiting: [old, before] })]))
  expect(ShownNotification.asked).toBe(0)
  expect(told()).toEqual([])
  await turnOn()
  expect(ShownNotification.asked).toBe(1)
  const now = demo({ waiting: [old, before, asks('r3', 'rm -rf secret')] })
  await becomes(reading([now]))
  expect(told()).toEqual(['Demo: asks for permission'])
  expect(ShownNotification.shown[0]!.options.body).toBe('')
  await becomes(reading([now]))
  expect(told()).toHaveLength(1)
  act(() => ShownNotification.shown[0]!.onclick!())
  await until(() => app!.path() === '/projects/p1/threads/t1')
  expect(window.location.hash).toBe('#permission-r3')
  expect(focus).toHaveBeenCalled()
  // Answered: it does not stay on the screen.
  ShownNotification.shown[0]!.closed = false
  await becomes(reading([demo({})]))
  expect(ShownNotification.shown[0]!.closed).toBe(true)
})

it('many at once are one, with their titles only where the person allowed them', async () => {
  await open([demo({}), stands(second)], { url: '/projects/p1?settings=notifications' })
  await turnOn()
  await press('Show titles too')
  await becomes(reading([
    demo({ waiting: [asks('r1', 'Run the tests')], stopped: [stopped('limit', 'Paint', { ended_at: secondsAgo(0) })] }),
    stands(second, { waiting: [asks('r2', 'Build')] }),
  ]))
  expect(told()).toEqual(['3 things wait in 2 projects'])
  expect(plain(ShownNotification.shown[0]!.options.body)).toContain('Demo: asks for permission\nRun the tests')
  act(() => ShownNotification.shown[0]!.onclick!())
  await until(() => app!.path() === '/today')
})

it('does not tell of the place the person has in front of them', async () => {
  vi.spyOn(document, 'hasFocus').mockReturnValue(true)
  await open([demo({})], { url: '/projects/p1/threads/t1?settings=notifications' })
  await turnOn()
  await becomes(reading([demo({ waiting: [asks('r1', 'Here')] })]))
  expect(told()).toEqual([])
  await becomes(reading([demo({ waiting: [asks('r1', 'Here'), asks('r2', 'There', { at: at({ request_id: 'r2', thread_id: 't2' }) })] })]))
  expect(told()).toEqual(['Demo: asks for permission'])
})

it('says so where the browser refuses, and shows nothing', async () => {
  ShownNotification.answer = 'denied'
  await open([demo({})], { url: '/projects/p1?settings=notifications' })
  await press('Show notifications')
  await until(() => app!.text().includes('This browser blocks notifications from this address.'))
  expect(nameOf('Show notifications')!.checked).toBe(false)
  await becomes(reading([demo({ waiting: [asks('r1', 'Run')] })]))
  expect(told()).toEqual([])
})

it.each([
  ['no notifications', () => { Reflect.deleteProperty(globalThis, 'Notification') }],
  // As an address it does not trust, and as some web views do.
  ['no locks', () => { Object.defineProperty(navigator, 'locks', { configurable: true, value: null }) }],
])('says so where the browser has %s, and the page still works', async (_name, without) => {
  without()
  vi.spyOn(document, 'hasFocus').mockReturnValue(true)
  await open([demo({})], { url: '/projects/p1?settings=notifications' })
  await until(() => app!.text().includes('This browser cannot show notifications from this address.'))
  expect(nameOf('Show notifications')!.disabled).toBe(true)
})

it('a screen reader hears what begins to wait and that nothing does any more, and nothing between', async () => {
  await open([demo({ waiting: [asks('r1', 'Run')] })], { person: arabic })
  expect(heard()).toBe('')
  const both = [asks('r1', 'Run'), waits('question', 'Which store first?', { at: at({ item_id: 'q1', thread_id: 't2' }) })]
  await becomes(reading([demo({ waiting: both })]))
  expect(heard()).toBe('Demo: يسألك')
  await becomes(reading([demo({ waiting: both.slice(0, 1) })]))
  expect(heard()).toBe('Demo: يسألك')
  await becomes(reading([demo({ unread: [lost('permissions')] })]))
  expect(heard()).toBe('Demo: يسألك')
  await becomes(reading([demo({})]))
  expect(heard()).toBe('لم يعد شيء ينتظرك.')
})
