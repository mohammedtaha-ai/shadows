// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { Item } from '@/api/extensions'
import type { ItemTrial, Tried } from '@/api/item-trials'
import { answers } from '@/test/fake-daemon'
import { startApp, until, type Answer, type TestApp } from '@/test/test-app'

const skill: Item = { id: '22222222-2222-4222-8222-222222222222', name: 'order-total', description: 'Adds orders up.' }
const ROUTE = `/api/aylul/extensions/skill/${skill.id}/trial`
const shown: ItemTrial = {
  digest: 'first',
  running: false,
  trial: {
    input: { path: 'trial/orders.csv', text: 'SAR,order,100' },
    good: { path: 'trial/good.json', text: '{"SAR":100}' },
    command: ['node', 'trial/check.mjs', 'two words'],
    seconds: 20,
    limits: ['It does not convert currencies.'],
  },
}
const tried = (state: Tried['state']): Tried => ({ state, at: '2026-12-25T10:00:00Z', took_ms: 240, system: 'windows x86_64' })

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; window.localStorage.clear() })

async function open(overrides: Record<string, Answer>) {
  app = await startApp('/extensions/library?kind=skill', {
    ...answers(),
    'GET /api/aylul/extensions': { plugins: [], skills: [skill], mcp: [] },
    ...overrides,
  })
  const a = app
  await until(() => a.button('order-total') !== undefined || a.text().includes('Adds orders up.'))
  return a
}
const row = () => document.querySelector<HTMLButtonElement>('button[aria-label="Open order-total"]')

it('an item shows its command and limits before anything runs, and the press runs what was shown', async () => {
  let result: Tried | undefined
  const a = await open({
    'GET /api/aylul/extensions': () => Response.json({
      plugins: [], skills: [skill], mcp: [], ...(result && { tried: { [skill.id]: result } }),
    }),
    [`GET ${ROUTE}`]: shown,
    [`POST ${ROUTE}`]: () => {
      result = tried('failed')
      return Response.json({ ...shown, tried: result, output: 'SAR: 140, and it should be 100' })
    },
  })
  expect(a.text()).toContain('Not tried here')
  act(() => row()!.click())
  await until(() => a.button('Run the check') !== undefined)
  expect(a.text()).toContain('node trial/check.mjs "two words"')
  expect(a.text()).toContain('It does not convert currencies.')
  expect(a.calls).not.toContain(`POST ${ROUTE}`)

  act(() => a.button('Run the check')!.click())
  await until(() => a.text().includes('SAR: 140, and it should be 100'))
  expect(a.bodies.at(-1)).toMatchObject({ digest: 'first' })
  expect(a.text()).toMatch(/Tried here on .+: failed/)
  act(() => a.button('Library')!.click())
  await until(() => row() !== null && /: failed/.test(a.text()))
})

it('an item that changed since is refused and read again, and never shows an older answer as its own', async () => {
  let current = shown
  const a = await open({
    [`GET ${ROUTE}`]: () => Response.json(current),
    [`POST ${ROUTE}`]: () => {
      current = { ...shown, digest: 'second', tried: tried('earlier_version'), output: 'an older answer' }
      return Response.json({ error: { code: 'REVISION_CONFLICT', message: 'Refresh and review it again.' } }, { status: 409 })
    },
  })
  act(() => row()!.click())
  await until(() => a.button('Run the check') !== undefined)
  act(() => a.button('Run the check')!.click())
  await until(() => a.text().includes('Tried on an earlier version'))
  expect(document.querySelector('[role="alert"]')).not.toBeNull()
  expect(a.text()).not.toContain('an older answer')
  expect(a.text()).not.toMatch(/Tried here/)
})

it('a check already running cannot be started a second time from the page', async () => {
  const a = await open({ [`GET ${ROUTE}`]: { ...shown, running: true } })
  act(() => row()!.click())
  await until(() => a.button('The check is running…') !== undefined)
  expect(a.button('The check is running…')!.disabled).toBe(true)
})
