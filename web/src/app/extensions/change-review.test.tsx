// @vitest-environment happy-dom
import {remember} from './change-attempt'
import type {NativeChange} from '@/api/native-changes'
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp
afterEach(() => { app?.unmount(); sessionStorage.clear() })
const url = '/extensions?cli=codex&item=k1'
const root = '/api/extensions/native/codex'
const post = 'POST ' + root + '/changes'
const open = async (action = 'install', availability = 'ready') => {
  const table = answers()
  const item = { key: 'k1', name: 'Kit', scope: 'profile', installed: action === 'remove', availability,
    revision: 'r1', marketplace: 'verified', kind: 'plugin', description: 'Kit description' }
  const profile = { profile_id: 'p', profile_label: 'Dedicated' }
  table['GET ' + root] = { ...profile, cli: 'codex', items: [item], marketplaces: [], snapshot: 's', status: 'ready', stale: false }
  table['GET ' + root + '/items/k1'] = { ...profile, item, inventory: 'complete', components: [], impact: 'Profile only', actions: [action] }
  app = await startApp(url, table)
  await until(() => app.text().includes('Profile only'))
  return table
}
function click(label: string) { act(() => app.button(label)!.click()) }
const lost = () => { throw new Error('lost') }

it('reads the receipt before offering recovery after timeout',async()=>{
  const table=await open()
  table[post]=async (r:Request)=>{
    const body=await r.json() as {command_id:string}
    table['GET '+root+'/changes/'+body.command_id]={...body,cli:'codex',state:'unknown'}
    return Response.json({code:'REQUEST_TIMEOUT',message:'timeout'},{status:504})
  }
  click('Review installation')
  click('Install in Codex')
  await until(()=>!!app.button('Reconcile'))
  expect(app.calls.filter(c=>c===post)).toHaveLength(1)
  const id=(app.bodies[0] as {command_id:string}).command_id
  remember('codex',app.bodies[0] as NativeChange,true)
  expect(app.calls).toContain('GET '+root+'/changes/'+id)
})

it('lost_install_and_reload_preserve_one_attempt', async () => {
  const table = await open()
  table[post] = lost
  click('Review installation')
  const confirm = app.button('Install in Codex')!
  act(() => { confirm.click(); confirm.click() })
  await until(() => app.button('Check status')?.disabled === false)
  expect(app.calls.filter(c => c === post)).toHaveLength(1)
  const { command_id } = app.bodies[0] as { command_id: string }
  const receipt = { command_id, action: 'install', cli: 'codex', item_key: 'k1' }
  table['GET ' + root + '/changes/' + command_id] = { ...receipt, state: 'unknown' }
  table[post + '/' + command_id + '/reconcile'] = { ...receipt, state: 'observed_present' }
  app.unmount()
  app = await startApp(url, table)
  await until(() => !!app.button('Check status'))
  click('Check status')
  await until(() => !!app.button('Reconcile'))
  click('Reconcile')
  await until(() => app.text().includes('Observed installed'))
  expect(app.calls.filter(c => c.startsWith('POST'))).toEqual([post + '/' + command_id + '/reconcile'])
  expect(app.calls.some(c => c.startsWith('PUT'))).toBe(false)
})

it('only retries a missing receipt explicitly and preserves the exact request', async () => {
  const table = await open()
  table[post] = lost
  click('Review installation')
  click('Install in Codex')
  await until(() => app.button('Check status')?.disabled === false)
  const body = app.bodies[0] as { command_id: string }
  table['GET ' + root + '/changes/' + body.command_id] = () => Response.json({code:'NOT_FOUND',message:'Missing'}, {status:404})
  click('Check status')
  await until(() => !!app.button('Retry same request'))
  table[post] = () => Response.json({ code:'REVISION_CONFLICT',message:'Changed' }, {status:409})
  click('Retry same request')
  await until(() => app.text().includes('Review again'))
  expect(app.bodies).toEqual([body, body])
})

it('cancels a removal without changing installation', async () => {
  await open('remove')
  click('Review removal')
  expect(app.button('Remove from Codex')).toBeDefined()
  click('Cancel')
  expect(app.calls.some(c => c.startsWith('POST'))).toBe(false)
})

it('keeps setup in the provider', async () => {
  await open('install', 'setup_required')
  expect(app.text()).toContain('Needs setup')
  expect(app.button('Review installation')).toBeUndefined()
})

it.each(['succeeded', 'failed'])('handles a %s change without assigning a role', async state => {
  const table = await open()
  table[post] = async (req: Request) => Response.json({
    ...await req.json(), cli: 'codex', state, reason: state === 'failed' ? 'Provider refused' : null,
  })
  click('Review installation')
  click('Install in Codex')
  await until(() => app.text().includes(state === 'failed' ? 'Provider refused' : 'Review agent access'))
  expect(app.calls.filter(c => !c.startsWith('GET'))).toEqual([post])
})

it('keeps an unresolved attempt scoped to the original provider and profile', async () => {
  const table = await open()
  table[post] = lost
  click('Review installation')
  click('Install in Codex')
  await until(() => app.button('Check status')?.disabled === false)
  click('Claude Code')
  await until(() => !app.button('Check status'))
  app.unmount()
  const key = 'GET ' + root + '/items/k1'
  table[key] = { ...table[key] as object, profile_id: 'changed' }
  app = await startApp(url, table)
  await until(() => app.text().includes('Profile only'))
  expect(app.button('Check status')).toBeUndefined()
  expect(app.calls.some(c => c.startsWith('POST'))).toBe(false)
})
