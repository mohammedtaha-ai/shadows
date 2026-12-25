// @vitest-environment happy-dom
//
// A folder that holds work already is not greeted as an idea: it gets a first step that fits, as words
// in the message box that only the person sends.
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import { answers } from '@/test/fake-daemon'
import { startApp, typeInto, until, type Answer, type TestApp } from '@/test/test-app'

const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const languages = [
  { language: 'English', person: english, read: 'Start with reading the code', change: 'Start with one small change', begins: 'Read the code in this folder', changes: 'Make one small change in this project now',
    held: 'Your message box already holds words, so nothing was put there.', open: 'Open the box', idea: 'Idea', unread: 'Whether this folder holds files could not be read.' },
  { language: 'Arabic', person: { ...english, language: 'ar' } satisfies Person, read: 'ابدأ بقراءة الشيفرة', change: 'ابدأ بتغيير صغير', begins: 'اقرأ الشيفرة في هذا المجلد', changes: 'نفّذ الآن تغييرًا صغيرًا واحدًا في هذا المشروع',
    held: 'في صندوق رسالتك كلمات، فلم يُوضع فيه شيء.', open: 'افتح الصندوق', idea: 'فكرة', unread: 'تعذّرت معرفة هل في هذا المجلد ملفات.' },
]
const listing = (...paths: string[]) => ({
  entries: paths.map(path => ({ path, kind: 'file', language: 'rust', excluded_reason: null })), generation: 1, next: null, observed_at: '2026-11-01T12:00:00Z', state: 'ready',
})

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; window.localStorage.clear() })

async function open(url: string, person: Person, overrides: Record<string, Answer> = {}) {
  return app = await startApp(url, {
    ...answers({ person }), 'GET /api/projects/p1/threads': [], 'GET /api/projects/p1/executions': [],
    'GET /api/projects/p1/code/git': { state: 'no_repository' },
    'GET /api/projects/p1/code/files': listing('src/main.rs'), ...overrides,
  }, person)
}
const said = () => document.querySelector('main')?.textContent ?? ''
const press = (label: string) => act(async () => {
  [...document.querySelectorAll<HTMLElement>('main button, main a')].find(one => one.textContent?.includes(label))!.click()
})
const box = () => document.querySelector<HTMLTextAreaElement>('main [data-composer-input] textarea')
const sent = (a: TestApp) => a.calls.filter(call => call.startsWith('POST') && call.includes('threads'))

it.each(languages)('puts the first step in the box of a new conversation, and leaves the sending to the person, in $language', async t => {
  const a = await open('/projects/p1', t.person)
  await until(() => said().includes(t.read) && said().includes(t.change))
  expect([...document.querySelectorAll('main ol li')].some(step => step.textContent?.includes(t.idea))).toBe(false)
  await press(t.read)
  await until(() => box()?.value.startsWith(t.begins) === true)
  expect(location.pathname).toBe('/projects/p1/new')
  // The person goes on writing after the words, not before them.
  expect(box()!.selectionStart).toBe(box()!.value.length)
  // The same two ways stand under the box: the other one takes the place of words nobody touched.
  await press(t.change)
  await until(() => box()?.value.startsWith(t.changes) === true)
  expect(box()!.value).not.toContain(t.begins)
  expect(box()!.selectionStart).toBe(box()!.value.length)
  expect(sent(a)).toEqual([])
})

it.each(languages)('keeps the words a person already wrote, and says that nothing was put there, in $language', async t => {
  await open('/projects/p1/new', t.person)
  await until(() => box() !== null && said().includes(t.read))
  await act(async () => typeInto(box()!, 'Mine'))
  await press(t.read)
  await until(() => said().includes(t.held))
  expect(box()!.value).toBe('Mine')
  app!.unmount()
  await open('/projects/p1', t.person)
  await until(() => said().includes(t.change))
  await press(t.change)
  await until(() => said().includes(t.held))
  await press(t.open)
  await until(() => box()?.value === 'Mine')
})

it.each([
  ['an empty folder', { 'GET /api/projects/p1/code/files': listing() }],
  ['a project whose vision was begun', { 'GET /api/projects/p1/stage': { stage: 'vision', missing: ['users'], drift: [], map_revision: 0 } }],
])('keeps the stages of %s', async (_, over) => {
  await open('/projects/p1', english, over)
  await until(() => document.querySelector('main ol li[aria-current="step"]') !== null)
  expect(said()).not.toContain('Start with reading the code')
})

it.each(languages)('says so when the folder could not be looked at, and asks again, in $language', async t => {
  let down = true
  await open('/projects/p1', t.person, { 'GET /api/projects/p1/code/files': () => down
    ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'away' }, { status: 500 }) : Response.json(listing('src/main.rs')) })
  await until(() => said().includes(t.unread))
  expect(said()).not.toContain(t.read)
  down = false
  await press(t.person.language === 'ar' ? 'إعادة المحاولة' : 'Retry')
  await until(() => said().includes(t.read))
})
