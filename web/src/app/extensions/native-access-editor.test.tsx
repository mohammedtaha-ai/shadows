// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp
afterEach(() => app?.unmount())
const url = '/extensions?cli=codex&item=k1&project=p1&profile=profile-a'
const path = '/api/projects/p1/native-access/codex'
const item = { key: 'k1', kind: 'skill', name: 'Layout', installed: true, description: 'Layout rules', marketplace: 'Source',
  scope: 'profile', availability: 'ready', revision: 'r2' }
const access = { project_id: 'p1', profile_id: 'profile-a', cli: 'codex', revision: 7, complete: true, saved: [],
  rules: ['planner','ui_ux'].map(role => ({ role, item, enabled: false, effective: 'excluded', applies: 'next_open',
    scope: role === 'planner' ? 'provider' : 'agent' })) }
function data() {
  const table = answers()
  table['GET ' + path] = access
  table['GET /api/extensions/native/codex/items/k1'] = { profile_id: 'profile-a', profile_label: 'Dedicated', item,
    inventory: 'complete', components: [], impact: 'Profile only', actions: [] }
  return table
}
it('cannot_grant_provider_or_stale_access', async () => {
  const table = data()
  table['PUT ' + path] = () => Response.json({ code: 'REVISION_CONFLICT', message: 'Changed' }, {status:409})
  app = await startApp(url, table)
  await until(() => !!app.checkbox('UI/UX Designer'))
  expect(app.checkbox('Planner')).toBeUndefined()
  expect(app.button('Save access')?.disabled).toBe(true)
  act(() => app.checkbox('UI/UX Designer')!.click())
  act(() => app.button('Save access')!.click())
  await until(() => app.text().includes('Review changes'))
  expect(app.checkbox('UI/UX Designer')?.checked).toBe(true)
  expect(app.button('Save access')?.disabled).toBe(true)
  expect(app.bodies[0]).toMatchObject({expected_revision:7, expected_profile:'profile-a',
    changes:[{item_key:'k1', item_revision:'r2', enabled:true, role:'ui_ux'}]})
  expect(app.calls.filter(c=>c.startsWith('POST'))).toEqual([])
})

it('retries a lost save with the same command identity', async () => {
  const table = data()
  table['PUT ' + path] = () => { throw new Error('lost') }
  app = await startApp(url, table)
  await until(() => !!app.checkbox('UI/UX Designer'))
  act(() => app.checkbox('UI/UX Designer')!.click())
  act(() => app.button('Save access')!.click())
  await until(() => !!app.button('Retry save'))
  table['PUT ' + path] = () => {
    table['GET ' + path] = {...access, revision:8, saved:[{item_key:'k1',item_revision:'r2',role:'ui_ux'}]}
    return Response.json({project_id:'p1',cli:'codex',profile_id:'profile-a',revision:8})
  }
  act(() => app.button('Retry save')!.click())
  await until(() => app.text().includes('Access saved'))
  expect(app.bodies).toHaveLength(2)
  expect(app.bodies[0]).toEqual(app.bodies[1])
})

it('revokes an unavailable plugin without sending its exclusion list in the command', async () => {
  const table = data()
  table['GET ' + path] = {...access,complete:false,rules:[],saved:[
    {item_key:'k1',item_revision:'r1',role:'ui_ux',skills_off:['child']},
  ]}
  table['PUT ' + path] = () => {
    table['GET ' + path] = {...access, revision:8}
    return Response.json({project_id:'p1',cli:'codex',profile_id:'profile-a',revision:8})
  }
  app = await startApp(url, table)
  await until(() => !!app.button('Revoke access for UI/UX Designer'))
  act(() => app.button('Revoke access for UI/UX Designer')!.click())
  await until(() => app.bodies.length > 0)
  expect(app.bodies[0]).toMatchObject({changes:[{item_key:'k1',item_revision:'r1',role:'ui_ux',enabled:false}]})
  expect(JSON.stringify(app.bodies[0])).not.toContain('skills_off')
})
