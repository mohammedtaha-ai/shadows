// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import type { FileDifference } from '@/api/code'
import { startApp, type TestApp, typeInto, until } from '@/test/test-app'
import { attemptOfWork, runOfWork, unjudgedAnswers, workAnswers, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
beforeEach(() => { window.localStorage.clear() })
afterEach(() => { app?.unmount(); app = undefined })

const SEND = 'POST /api/works/k1/send-back'
type Line = [op: 'context' | 'add' | 'remove', text: string]
const difference = (...lines: Line[]): FileDifference => ({
  state: 'changed', added: 2, removed: 1, cut: false,
  hunks: [{ path: 'shop/orders.ts', old_start: 10, new_start: 10, lines: lines.map(([op, text]) => ({ op, text })) }],
})
const first = difference(['context', 'const cart = read()'], ['remove', 'let sum = 1'], ['add', 'let sum = 0'], ['add', 'let tax = 2'], ['context', 'return sum'])
const withLines = (lines: FileDifference = first, given = workAnswers()) => ({ ...given, 'GET /api/works/k1/difference': lines })

const row = () => [...document.querySelectorAll('button[aria-expanded]')].find(button => button.textContent.includes('orders.ts')) as HTMLButtonElement
async function open(answers: Record<string, unknown>) {
  app = await startApp('/projects/p1/works/k1', answers as never)
  await until(() => row() !== undefined && app!.buttons('Reject').length + app!.buttons('Delete its copy').length + app!.buttons('Accept').length > 0)
  act(() => row().click())
  await until(() => document.querySelectorAll('[data-diff]').length > 0)
}
const press = (name: string) => act(() => app!.button(name)!.click())
const key = (name: string, over: KeyboardEventInit = {}) =>
  act(() => { document.activeElement!.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true, ...over })) })
const note = () => document.querySelector<HTMLTextAreaElement>('[data-note] textarea')
const form = () => document.querySelector<HTMLElement>('[data-send-back]')
const send = () => [...form()!.querySelectorAll('button')].find(button => button.textContent === 'Send back')!
const lineOf = (text: string) => [...document.querySelectorAll('[data-diff]')].find(line => line.textContent.includes(text))!
/** What stands under a line of the difference. */
const below = (text: string) => lineOf(text).nextElementSibling?.textContent ?? ''
const sentWords = () => app!.bodies.flatMap(body => (body as { words?: string }).words ?? [])
const commands = () => app!.bodies.flatMap(body => (body as { words?: string; command_id: string }).words === undefined ? [] : [(body as { command_id: string }).command_id])

async function write(button: string, words: string) {
  press(button)
  await until(() => note() !== null)
  typeInto(note()!, words)
  press('Done')
  await until(() => note() === null)
}
async function openForm() {
  act(() => [...document.querySelectorAll('button')].find(button => button.textContent.startsWith('Send back'))!.click())
  await until(() => form() !== null)
}

it('keeps a note beside its line through a reload, counted where the work is sent back', async () => {
  await open(withLines())
  expect(app!.button('Send back')).toBeDefined()
  await write('Write a note on line 11', 'Start from the saved sum')
  expect(below('let sum = 0')).toContain('Start from the saved sum')
  expect(app!.button('Send back')).toBeUndefined()
  app!.unmount()
  await open(withLines())
  expect(below('let sum = 0')).toContain('Start from the saved sum')
  expect([...document.querySelectorAll('button')].find(button => button.textContent.startsWith('Send back'))!.textContent).toContain('notes: 1')
  // Emptied, it is no note any more.
  press('Change')
  await until(() => note() !== null)
  typeInto(note()!, '')
  press('Done')
  expect(app!.button('Send back')).toBeDefined()
})

it('takes several lines by the keyboard alone, and gives the keyboard back to them', async () => {
  await open(withLines())
  act(() => app!.button('Write a note on line 10')!.focus())
  key('ArrowDown')
  expect(document.activeElement!.getAttribute('aria-label')).toBe('Write a note on a line that was taken out')
  key('ArrowDown')
  key('ArrowDown', { shiftKey: true })
  expect(document.activeElement!.getAttribute('aria-label')).toBe('Write a note on lines 11 to 12')
  act(() => (document.activeElement as HTMLElement).click())
  await until(() => note() !== null && document.activeElement === note())
  // Beneath the last of its lines.
  expect(lineOf('let tax = 2').nextElementSibling!.contains(note())).toBe(true)
  key('Escape')
  await until(() => note() === null)
  await until(() => document.activeElement!.getAttribute('aria-label') === 'Write a note on lines 11 to 12')
})

it('takes the lines a mouse is drawn over', async () => {
  await open(withLines())
  const at = (type: string, on: Element, buttons: number) =>
    act(() => { on.dispatchEvent(new PointerEvent(type, { bubbles: true, buttons, button: 0, pointerType: 'mouse' })) })
  at('pointerdown', app!.button('Write a note on line 10')!, 1)
  at('pointerover', lineOf('let tax = 2'), 1)
  at('pointerup', lineOf('let tax = 2'), 0)
  await until(() => note() !== null)
  expect(note()!.closest('[data-note]')!.textContent).toContain('lines 10 to 12')
})

it('sends the person’s sentence, then each note with its file, its line and the text of that line, and keeps all of it until they arrive', async () => {
  let down = true
  await open({ ...withLines(), [SEND]: () => {
    if (down) throw new TypeError('Failed to fetch')
    return Response.json(workFixture({ state: 'open', result: null }))
  } })
  await write('Write a note on line 12', 'The tax is per country')
  await write('Write a note on line 11', 'Start from the saved sum')
  await openForm()
  typeInto(form()!.querySelector('textarea')!, 'Two things are wrong')
  // Until their lines are found again, it says why nothing can be sent.
  expect(send().disabled).toBe(form()!.textContent.includes('Finding the lines'))
  await until(() => !send().disabled)
  act(() => send().click())
  await until(() => form()!.querySelector('[role="alert"]') !== null)
  expect(sentWords()).toEqual([[
    'Two things are wrong', 'orders.ts:11\n> let sum = 0\nStart from the saved sum', 'orders.ts:12\n> let tax = 2\nThe tax is per country',
  ].join('\n\n')])
  expect(below('let sum = 0')).toContain('Start from the saved sum')
  down = false
  act(() => send().click())
  await until(() => form() === null)
  expect(new Set(commands()).size).toBe(1)
  expect(document.querySelector('[data-note]')).toBeNull()
  expect(Object.keys(window.localStorage).filter(kept => kept.startsWith('shadows.unsent.'))).toEqual([])
})

it('sends notes with no sentence over them, and after a reload as the same command', async () => {
  let down = true
  const answers = { ...withLines(), [SEND]: () => {
    if (down) throw new TypeError('Failed to fetch')
    return Response.json(workFixture({ state: 'open', result: null }))
  } }
  await open(answers)
  await openForm()
  expect(send().disabled).toBe(true)
  await write('Write a note on line 11', 'Start from the saved sum')
  // One more on lines that begin where the first one's do.
  await until(() => document.activeElement!.getAttribute('aria-label') === 'Write a note on line 11')
  key('ArrowDown', { shiftKey: true })
  await write('Write a note on lines 11 to 12', 'Why both')
  await until(() => !send().disabled)
  act(() => send().click())
  await until(() => form()!.querySelector('[role="alert"]') !== null)
  const before = commands()
  app!.unmount()
  // A browser may hand its records back in any order.
  const kept = Object.entries(window.localStorage).toReversed()
  window.localStorage.clear()
  for (const [name, value] of kept) window.localStorage.setItem(name, value)
  down = false
  await open(answers)
  await openForm()
  await until(() => !send().disabled)
  act(() => send().click())
  await until(() => form() === null)
  expect(commands()).toEqual(before)
})

it('says that the lines of a note are gone after a new try, and sends it only when told to', async () => {
  const answers = { ...withLines(first, unjudgedAnswers()), [SEND]: workFixture({ state: 'open', result: null, result_tree: null }) }
  await open(answers)
  await write('Write a note on line 11', 'Start from the saved sum')
  await write('Write a note on line 12', 'The tax is per country')
  app!.unmount()
  const second = attemptOfWork({ id: 'a2', number: 2, commit: 'dddddddddddd' })
  await open({
    ...answers, 'GET /api/works/k1/difference': difference(['context', 'const cart = read()'], ['add', 'let sum = saved()'], ['add', 'let tax = 2']),
    'GET /api/workflows/w1/versions/1/tasks/1': runOfWork({}, second), 'GET /api/workflows/w1/versions/1/tasks/1/attempts': [second, attemptOfWork()],
    'GET /api/attempts/a2/checks': { checks: [], confirmation: { state: 'none' } }, 'GET /api/attempts/a2/changes': { declared: [], files: [], writes: 0, source: 'commit', more: 0 },
  })
  expect(app!.text()).toContain('no longer')
  expect(below('let tax = 2')).toContain('the result before this one')
  await openForm()
  await until(() => !send().disabled)
  expect(form()!.textContent).toContain('Start from the saved sum')
  act(() => send().click())
  await until(() => form() === null)
  expect(sentWords()).toEqual(['orders.ts:12\n> let tax = 2\nThe tax is per country'])
  // What did not go is still here.
  await openForm()
  act(() => form()!.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click())
  await until(() => !send().disabled)
  act(() => send().click())
  await until(() => sentWords().length === 2)
  expect(sentWords()[1]).toContain('> let sum = 0\nStart from the saved sum')
  expect(sentWords()[1]).toContain('no longer there')
})

it('says before the send that the words are more than Core takes, and loses none of them', async () => {
  await open(withLines())
  await write('Write a note on line 11', 'Start from the saved sum')
  await openForm()
  const field = () => form()!.querySelector('textarea')!
  typeInto(field(), 'س'.repeat(1_100_000))
  await until(() => form()!.textContent.includes('Nothing was sent'))
  expect(send().disabled).toBe(true)
  typeInto(field(), 'Shorter')
  await until(() => !send().disabled)
  expect(below('let sum = 0')).toContain('Start from the saved sum')
  expect(sentWords()).toEqual([])
})

it.each([
  ['rejected', { state: 'rejected' }], ['in the person’s files', { state: 'applied', applied_commit: 'cccccccccccc' }],
  ['a conversation’s own', { owner: { kind: 'thread', thread_id: 't1' } }],
] as const)('begins no note on a work that cannot go back, and keeps the ones there to read and copy: %s', async (_, over) => {
  await open(withLines())
  await write('Write a note on line 11', 'Start from the saved sum')
  app!.unmount()
  await open(withLines(first, workAnswers({ work: workFixture(over as never) })))
  expect(app!.button('Write a note on line 11')).toBeUndefined()
  expect(below('let sum = 0')).toContain('Start from the saved sum')
  expect(app!.button('Copy this note')).toBeDefined()
  expect(app!.button('Change')).toBeUndefined()
})
