// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import type { DirectGrant, EffectiveMode, WorkModes } from '@/api/work-modes'
import { answers } from '@/test/fake-daemon'
import { dialogButton, startApp, type TestApp, typeInto, until } from '@/test/test-app'

let app: TestApp | undefined
beforeEach(() => { window.localStorage.clear() })
afterEach(() => { app?.unmount(); app = undefined })

const inForce = (over: Partial<EffectiveMode> = {}): EffectiveMode => ({ mode: 'isolated', from: 'default', stricter_because: null, grant: null, ...over })
const modesFixture = (over: Partial<WorkModes> = {}): WorkModes => ({
  in_force: inForce(), set: null, roles: [{ role: 'executor', set: null, in_force: inForce() }], policy: { kind: 'none' }, copies: [], direct: [], ...over,
})
const grant: DirectGrant = {
  id: 'g1', project_id: 'p1', owner: { kind: 'task', workflow_id: 'w1', version: 1, task: 1 }, agent: 'Codex', paths: ['src/**'], ends_at: null,
  granted_at: '2026-12-24T10:00:00Z', ended_at: null,
}

async function open(modes: WorkModes, more: Parameters<typeof startApp>[1] = {}) {
  app = await startApp('/projects/p1/settings?section=work', { ...answers(), 'GET /api/projects/p1/work-modes': modes, ...more })
  await until(() => document.querySelector('fieldset') !== null)
}
const choice = (group: string, label: string) => {
  const set = [...document.querySelectorAll('fieldset')].find(one => one.querySelector('legend')?.textContent === group)!
  return [...set.querySelectorAll('label')].find(one => one.textContent.startsWith(label))?.querySelector('input')
}
const field = (label: string) => {
  const id = [...document.querySelectorAll('label')].find(one => one.textContent === label)?.getAttribute('for')
  return document.getElementById(id!) as HTMLInputElement
}
const body = (key: string) => app!.bodies.map(one => one as Record<string, unknown>).filter(one => key in one)

it('offers no way to choose the person’s own folder as a setting, and says where that is given', async () => {
  await open(modesFixture())
  expect(document.querySelectorAll('fieldset input[type="radio"]')).toHaveLength(5)
  expect([...document.querySelectorAll('fieldset')].map(set => set.textContent).join()).not.toContain('In your folder')
  expect(app!.text()).toContain('Writing straight into your folder is not a setting.')
})

it('saves a choice for the project and for one kind of agent, each on its own', async () => {
  const saved = modesFixture({ set: 'autonomous', in_force: inForce({ from: 'project', stricter_because: { kind: 'policy', rule: { rule: 'no_policy' } } }) })
  await open(modesFixture(), { 'PUT /api/projects/p1/work-modes': saved })
  act(() => choice('Where agents write in this project', 'Applies by your rules')!.click())
  await until(() => choice('Where agents write in this project', 'Applies by your rules')!.checked && app!.text().includes('What counts now:'))
  expect(app!.text()).toContain('What counts now: Separate files')
  act(() => choice('Agents that carry out tasks', 'Separate files')!.click())
  await until(() => body('mode').length === 2)
  expect(body('mode').map(({ role, mode }) => [role, mode])).toEqual([[null, 'autonomous'], ['executor', 'isolated']])
})

it('shows a setting nobody can read as unread, held to the strictest, with nothing chosen for the person', async () => {
  await open(modesFixture({ in_force: inForce({ stricter_because: { kind: 'unreadable_setting' } }), policy: { kind: 'unreadable' } }))
  expect(choice('Where agents write in this project', 'Separate files')!.checked).toBe(false)
  expect(app!.text()).toContain('the strictest counts: separate files')
  expect(app!.text()).toContain('The saved rules cannot be read, so every result waits for you.')
})

it('says what incomplete rules miss and that everything waits, and saves numbers typed in Arabic digits', async () => {
  const policy = { max_files: 5, max_lines: null, sensitive: ['.env'], allow_new_dependencies: false }
  await open(modesFixture({ policy: { kind: 'set', policy } }), {
    'PUT /api/projects/p1/work-policy': modesFixture({ policy: { kind: 'set', policy: { ...policy, max_lines: 200 } } }),
  })
  expect(app!.text()).toContain('every result still waits for you. Missing: the most lines.')
  typeInto(field('The most lines it may add and remove together'), 'many')
  await until(() => app!.text().includes('Write a whole number, or leave it empty.'))
  expect(app!.button('Save the rules')!.disabled).toBe(true)
  typeInto(field('The most lines it may add and remove together'), '٢٠٠')
  await until(() => !app!.button('Save the rules')!.disabled)
  act(() => app!.button('Save the rules')!.click())
  await until(() => app!.text().includes('Your rules are complete.'))
  expect(body('policy')[0]!.policy).toEqual({ ...policy, max_lines: 200 })
})

it('keeps what was typed when saving failed, through a reload too', async () => {
  const table = { 'PUT /api/projects/p1/work-copies': () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'busy' }, { status: 500 }) }
  await open(modesFixture(), table)
  typeInto(field('One path on each line, from the project’s folder'), '.env.local\n\nconfig/dev.json')
  await until(() => app!.button('Save the list')!.disabled === false)
  act(() => app!.button('Save the list')!.click())
  await until(() => document.querySelector('form [role="alert"]') !== null)
  expect(body('copies')[0]!.copies).toEqual(['.env.local', 'config/dev.json'])
  app!.unmount()
  await open(modesFixture(), table)
  expect(field('One path on each line, from the project’s folder').value).toContain('config/dev.json')
  expect(app!.text()).toContain('Not saved yet.')
})

it('withdraws a permission after saying that its agent is stopped', async () => {
  let live = true
  await open(modesFixture({ direct: [grant] }), {
    'GET /api/projects/p1/work-modes': () => Response.json(modesFixture({ direct: live ? [grant] : [] })),
    'DELETE /api/direct-grants/g1': () => { live = false; return Response.json({ ...grant, ended_at: '2026-12-25T10:00:00Z' }) },
  })
  expect(app!.text()).toContain('src/**')
  act(() => app!.button('Withdraw · Codex')!.click())
  await until(() => dialogButton('Withdraw') !== undefined)
  expect(document.querySelector('[role="dialog"]')!.textContent).toContain('If it is working now, it is stopped.')
  act(() => dialogButton('Withdraw')!.click())
  await until(() => app!.text().includes('No agent may write straight into your folder now.'))
  expect(app!.calls.filter(call => call.startsWith('DELETE'))).toHaveLength(1)
})
