// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { answers } from '@/test/fake-daemon'
import type { UsageReport, UsageTotals } from '@/api/usage'
import { startApp, until, type TestApp, type Answer } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; vi.restoreAllMocks() })

const totals = (over: Partial<UsageTotals> = {}): UsageTotals => ({ turns: 0, turns_without_tokens: 0, tokens_in: 0, cache_read: 0, cache_write: 0, tokens_out: 0, cost: null, ...over })
const cost = { amount: 0.44258739999999996, currency: 'USD', estimated: true, unpriced_turns: 0 }
const spent = { turns: 6, tokens_in: 42, cache_read: 178547, cache_write: 70242, tokens_out: 2775, cost }
const model = (name: string, over: Partial<UsageTotals>) => ({ model: name, provider_slug: 'm', provider_name: 'm', totals: totals(over) })
const report = (): UsageReport => ({
  totals: totals({ ...spent, turns: 10, turns_without_tokens: 4 }),
  days: [{ date: '2026-12-28', totals: totals() }, { date: '2026-12-29', totals: totals(spent) }],
  agents: [
    { agent_slug: 'claude', totals: totals(spent), models: [model('claude-opus-5-6', spent)] },
    { agent_slug: 'shadows', totals: totals({ turns: 4, turns_without_tokens: 4 }),
      models: [model('MiniMax-M2.5', { turns: 2, turns_without_tokens: 2 }), model('MiniMax-M3', { turns: 2, turns_without_tokens: 2 })] },
  ],
})
const nothing: UsageReport = { totals: totals(), days: [], agents: [] }
async function open(usage: Answer = report()) {
  const a = app = await startApp('/?settings=usage', { ...answers(), 'GET /api/aylul/usage': usage })
  return a
}
const figures = () => [...document.querySelectorAll('h3 + p')].map(value => value.textContent)
const card = (name: string) => [...document.querySelectorAll('h3')].find(heading => heading.textContent === name)?.parentElement?.textContent

it('each period asks for its own report in the browser’s zone', async () => {
  const requests: URL[] = []
  const a = await open((request: Request) => { requests.push(new URL(request.url)); return Response.json(report()) })
  await until(() => card('Tokens') !== undefined)
  expect(a.button('7 days')?.getAttribute('aria-pressed')).toBe('true')
  act(() => a.button('30 days')!.click())
  await until(() => requests.length === 2 && card('Tokens') !== undefined)
  expect(a.button('30 days')?.getAttribute('aria-pressed')).toBe('true')
  expect(a.button('7 days')?.getAttribute('aria-pressed')).toBe('false')
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone
  expect(requests.map(url => url.searchParams.get('time_zone'))).toEqual([zone, zone])
  expect(requests.map(url => new Date(url.searchParams.get('from')!).getHours())).toEqual([0, 0])
  expect(requests[1].searchParams.get('from')! < requests[0].searchParams.get('from')!).toBe(true)
})
it('the cards count every token once and each day keeps its own date', async () => {
  await open(); await until(() => card('Tokens') !== undefined)
  expect(figures()).toEqual(['251.6K', '10', '72%', '≈ $0.44'])
  expect(card('Tokens')).toContain('2.8K written by the model')
  expect(card('Turns')).toContain('4 used no tokens')
  expect(card('Estimated cost')).toContain('from list prices')
  expect([...document.querySelectorAll('ol button')].map(bar => bar.getAttribute('aria-label')))
    .toEqual(['Dec 28: 0 tokens', 'Dec 29: 251,606 tokens'])
})
it('an assistant without tokens has no bar, and several models open one by one', async () => {
  const a = await open(); await until(() => card('Tokens') !== undefined)
  const rows = [...document.querySelectorAll('h4')].map(heading => heading.closest('li')!)
  expect(rows[0].querySelector('[data-bar]')).not.toBeNull()
  expect(rows[1].textContent).toContain('4 turns, no tokens reported')
  expect(rows[1].querySelector('[data-bar]')).toBeNull()
  expect(a.text()).not.toContain('MiniMax-M3')
  act(() => a.button('2 models')!.click())
  expect(rows[1].textContent).toContain('MiniMax-M3')
})
it.each<[string, Partial<UsageTotals>, string, string]>([
  ['unpriced turns are said', { turns: 3, tokens_in: 5, cost: { ...cost, unpriced_turns: 2 } }, 'Estimated cost', '2 turns without a price are not in it'],
  ['a reported cost is not an estimate', { turns: 1, tokens_in: 5, cost: { ...cost, estimated: false } }, 'Cost', '$0.44as the provider reported'],
  ['an unknown price is not zero', { turns: 1, tokens_in: 5 }, 'Estimated cost', '–price not known'],
  ['no tokens is not an unknown price', { turns: 1, turns_without_tokens: 1 }, 'Estimated cost', '–no tokens to price'],
])('%s', async (_, over, name, said) => {
  await open({ ...nothing, totals: totals(over) })
  await until(() => card(name) !== undefined)
  expect(card(name)).toContain(said)
  expect(card(name)?.includes('≈')).toBe(over.cost?.estimated === true)
})
it('empty and failed usage are distinct, and Retry keeps the period', async () => {
  let fail = true
  const ranges: string[] = []
  const a = await open((request: Request) => { ranges.push(request.url); return fail ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Usage unavailable.' }, { status: 500 }) : Response.json(nothing) })
  await until(() => a.text().includes('Usage unavailable.'))
  expect(a.text()).not.toContain('No usage in this period.')
  fail = false; act(() => a.button('Retry')!.click())
  await until(() => a.text().includes('No usage in this period.'))
  expect(ranges[1]).toBe(ranges[0])
})
