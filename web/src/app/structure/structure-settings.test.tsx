// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import type { EffectiveStandards } from '@/api/design'
import type { ProjectStructure, StructureException, StructureOption } from '@/api/structures'
import { answers } from '@/test/fake-daemon'
import { dialogButton, startApp, type TestApp, typeInto, until } from '@/test/test-app'

let app: TestApp | undefined
beforeEach(() => { window.localStorage.clear() })
afterEach(() => { app?.unmount(); app = undefined })

const structure = (over: Partial<ProjectStructure> = {}): ProjectStructure => ({
  structure: { id: 'full', name: 'Full' }, number: 4, latest: 4, newer: null, does_not_fit: [], exceptions: [], ...over,
})
const options: StructureOption[] = [
  { id: 'full', name: 'Full', about: 'Layers.', number: 4, parts: ['backend', 'database'], does_not_fit: [] },
  { id: 'react', name: 'React', about: 'Pages.', number: 1, parts: ['frontend'], does_not_fit: [
    { what: 'missing_kind', kind: 'frontend' }, { what: 'unknown_kind', part_id: 'a', title: 'Core', kind: 'backend' }] },
  { id: 'house', name: 'House style', about: 'As this team builds.', number: 2, parts: ['app'], does_not_fit: [] },
]
const exception = (over: Partial<StructureException> = {}): StructureException => ({
  id: 'x1', path: 'src/legacy', to_layer: 'database.schema', reason: 'Until it is rewritten', granted_by: 'person', ends: null,
  state: 'granted', created_at: '2026-12-24T10:00:00Z', ...over,
})
const standards = {
  structure: { id: 'full', name: 'Full' }, additions: null,
  base: { version: 4, rules: [], parts: [{ name: 'database', owns: 'Data.', presence: 'required',
    layers: [{ id: 'schema', role: 'The tables', required: true, may_use: [] }] }] },
} as EffectiveStandards

const READ = 'GET /api/projects/p1/structure'
const page = '/projects/p1/settings?section=structure'
async function open(used: ProjectStructure, more: Parameters<typeof startApp>[1] = {}) {
  app = await startApp(page, { ...answers(), 'GET /api/projects/p1/standards': standards,
    'GET /api/projects/p1/structures': options, [READ]: used, ...more })
  await until(() => document.querySelector('[data-structure="full"]') !== null)
}
const card = (id: string) => document.querySelector<HTMLElement>(`[data-structure="${id}"]`)!
const pick = (id: string) => act(() => card(id).querySelector('input')!.click())
const field = (label: string) => {
  const id = [...document.querySelectorAll('[role="dialog"] label')].find(one => one.textContent === label)?.getAttribute('for')
  return document.getElementById(id!) as HTMLInputElement
}
const changes = () => app!.calls.filter(call => !call.startsWith('GET') && call.includes('/structure'))

it('says what would not fit a structure before it is chosen and chooses only on the button', async () => {
  const chosen = structure({ structure: { id: 'react', name: 'React' }, number: 1, latest: 1, does_not_fit: options[1]!.does_not_fit })
  let now = structure()
  await open(now, { [READ]: () => Response.json(now), 'PUT /api/projects/p1/structure': () => { now = chosen; return Response.json(now) } })
  expect(card('full').textContent).toContain('In use · version 4')
  expect(card('react')).toBeNull()
  act(() => app!.button('Choose another structure')!.click())
  expect(card('house').textContent).toContain('As this team builds.')
  pick('react')
  expect(card('react').textContent).toContain('It needs a part of the kind frontend, and your map has none.')
  expect(card('react').textContent).toContain('Part Core is of the kind backend, which it does not have.')
  expect(changes()).toEqual([])
  act(() => app!.button('Use React')!.click())
  await until(() => card('react').textContent!.includes('In use · version 1'))
  expect(app!.bodies.at(-1)).toMatchObject({ structure_id: 'react', number: 1 })
  expect(app!.button('Use React')).toBeUndefined()
  expect(document.activeElement).toBe(card('react').querySelector('input'))
})

it('moves to a newer version only when the person asks, after saying what it changes', async () => {
  await open(structure({ number: 3, newer: { number: 4, changes: ['Rule S9 is new'] } }), { 'PUT /api/projects/p1/structure': structure() })
  expect(card('full').textContent).toContain('You stay on version 3 until you move.')
  expect(card('full').textContent).toContain('Rule S9 is new')
  act(() => app!.button('Move to version 4')!.click())
  await until(() => changes().length === 1)
  expect(app!.bodies.at(-1)).toMatchObject({ structure_id: 'full', number: 4 })
})

it('grants an exception with the last day it holds', async () => {
  const granted = structure({ exceptions: [exception({ ends: { on: '2027-01-31' } })] })
  let now = structure()
  await open(now, { [READ]: () => Response.json(now),
    'POST /api/projects/p1/structure/exceptions': () => { now = granted; return Response.json(now) } })
  expect(app!.text()).toContain('No exceptions.')
  act(() => app!.button('Grant an exception')!.click())
  await until(() => field('The layer it may use')?.disabled === false)
  expect(dialogButton('Grant')!.disabled).toBe(true)
  typeInto(field('File or folder'), 'src/legacy')
  const layer = field('The layer it may use') as unknown as HTMLSelectElement
  act(() => { layer.value = 'database.schema'; layer.dispatchEvent(new Event('change', { bubbles: true })) })
  typeInto(field('Why'), 'Until it is rewritten')
  act(() => [...document.querySelectorAll('[role="dialog"] label')].find(one => one.textContent === 'After a day')!.querySelector('input')!.click())
  expect(dialogButton('Grant')!.disabled).toBe(true)
  typeInto(field('The last day it holds'), '2027-01-31')
  await until(() => !dialogButton('Grant')!.disabled)
  act(() => dialogButton('Grant')!.click())
  await until(() => app!.text().includes('src/legacy'))
  expect(app!.bodies.at(-1)).toMatchObject({
    path: 'src/legacy', to_layer: 'database.schema', reason: 'Until it is rewritten', ends: { on: '2027-01-31' },
  })
  expect(app!.text()).toContain('Granted. Agents are told at their next turn.')
})

it('keeps what was typed when Core refuses an exception', async () => {
  await open(structure(), { 'POST /api/projects/p1/structure/exceptions':
    () => Response.json({ code: 'INVALID_COMMAND', message: 'the path is outside the project' }, { status: 422 }) })
  act(() => app!.button('Grant an exception')!.click())
  await until(() => field('The layer it may use')?.disabled === false)
  typeInto(field('File or folder'), '../other')
  const layer = field('The layer it may use') as unknown as HTMLSelectElement
  act(() => { layer.value = 'database.schema'; layer.dispatchEvent(new Event('change', { bubbles: true })) })
  typeInto(field('Why'), 'Shared code')
  await until(() => !dialogButton('Grant')!.disabled)
  act(() => dialogButton('Grant')!.click())
  await until(() => document.querySelector('[role="dialog"] [role="alert"]') !== null)
  expect(document.querySelector('[role="dialog"]')!.textContent).toContain('the path is outside the project')
  expect(field('File or folder').value).toBe('../other')
  expect(field('Why').value).toBe('Shared code')
})

it('shows an ended exception as ended and withdraws one after asking', async () => {
  let now = structure({ exceptions: [exception({ state: 'expired', ends: { on: '2026-12-01' } }),
    exception({ id: 'x2', path: 'scripts', ends: { when: 'the importer is gone' } })] })
  await open(now, { [READ]: () => Response.json(now), 'DELETE /api/projects/p1/structure/exceptions/x2': () => {
    now = { ...now, exceptions: now.exceptions.slice(0, 1) }
    return Response.json(now)
  } })
  const rows = [...document.querySelectorAll('section[aria-label="Exceptions"] li')].map(row => row.textContent)
  expect(rows[0]).toContain('Agents are no longer told of it.')
  expect(rows[1]).toContain('Until this happens: the importer is gone')
  act(() => app!.button('Withdraw · scripts')!.click())
  await until(() => dialogButton('Withdraw') !== undefined)
  expect(changes()).toEqual([])
  act(() => dialogButton('Withdraw')!.click())
  await until(() => app!.button('Withdraw · scripts') === undefined && app!.text().includes('Withdrawn.'))
  expect(app!.button('Withdraw · src/legacy')).toBeDefined()
})

it('says the structure could not be read instead of showing none', async () => {
  app = await startApp(page, { ...answers(), 'GET /api/projects/p1/structures': options,
    [READ]: () => Response.json({ code: 'NOT_FOUND', message: 'project not found' }, { status: 404 }) })
  await until(() => app!.text().includes('The structure this project follows could not be read.'))
  expect(app.text()).not.toContain('No exceptions.')
  expect(document.querySelector('[data-structure]')).toBeNull()
})
