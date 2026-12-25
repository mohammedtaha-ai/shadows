// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { answers, noProjectTurns } from '@/test/fake-daemon'
import { usageKeys, type ProjectTurns, type ProviderUsage, type TurnTotals, type UsageReport } from '@/api/usage'
import { startApp, until, type TestApp, type Answer } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; vi.restoreAllMocks() })
const provider = (slug: string, label: string, input = 600, output = 400): ProviderUsage => ({ provider_slug: slug, provider_name: 'MiniMax', label, requests: 3, unreported: 0, tokens_in: input, tokens_out: output, cost: null, currency: null })
const holding = (parts: Partial<UsageReport>): UsageReport => ({ by_provider: [], by_model: [], project_turns: noProjectTurns, ...parts })
const report = () => holding({ by_provider: [provider('work', 'Work'), provider('home', 'Home', 300, 200)], by_model: [
  { model: 'm1', provider_slug: 'work', requests: 2, unreported: 0, tokens_in: 100, tokens_out: 10 },
  { model: 'm1', provider_slug: 'home', requests: 1, unreported: 0, tokens_in: 200, tokens_out: 20 },
  { model: 'm2', provider_slug: 'gone', requests: 1, unreported: 1, tokens_in: 0, tokens_out: 0 },
] })
const totals = (turns: number, given: Partial<TurnTotals> = {}): TurnTotals => ({ turns, unreported: 0, on_subscription: turns, tokens_in: 0, tokens_out: 0, ...given })
const everything = totals(6, { unreported: 3, on_subscription: 4, tokens_in: 1_234_000, tokens_out: 600 })
const projectTurns: ProjectTurns = {
  since: '2026-10-01T08:00:00.000Z',
  total: everything,
  by_project: [
    { project_id: 'p1', name: 'An older name', ...totals(4, { unreported: 1, tokens_in: 1_234_000, tokens_out: 600 }) },
    { project_id: 'gone', name: 'Shop', ...totals(2, { unreported: 2, on_subscription: 0 }) },
  ],
  by_agent: [{ harness: 'codex', model: 'gpt-5', ...everything }],
  by_session: [{ session: 'executor', ...everything }],
}
/** The rows of the list under `title`, as a person reads them. */
const rows = (title: string) => [...[...document.querySelectorAll('section')]
  .find(section => section.querySelector(':scope > h4')?.textContent === title)?.querySelectorAll('li') ?? []].map(row => row.textContent)
const table = (name: string) => [...document.querySelectorAll('table')].find(element => element.querySelector('caption')?.textContent === name)!
const period = () => document.querySelector<HTMLSelectElement>('select[aria-label="Period"]')!
async function open(usage: Answer = report()) {
  const a = app = await startApp('/?settings=usage', { ...answers(), 'GET /api/aylul/usage': usage })
  return a
}
function select(value: string) {
  const clock = vi.spyOn(Date, 'now').mockReturnValue(Date.parse('2026-10-21T12:00:00.000Z'))
  try { act(() => { period().value = value; period().dispatchEvent(new Event('change', { bubbles: true })) }) }
  finally { clock.mockRestore() }
}
it('Usage opens with Last 7 days', async () => {
  let request!: Request
  const a = await open((incoming: Request) => { request = incoming; return Response.json(report()) })
  await until(() => table('By provider') !== undefined)
  expect(document.querySelector('[data-slot="dialog-title"]')?.textContent).toBe('Usage')
  expect(period().value).toBe('7d'); expect(table('By model')).toBeDefined()
  const query = new URL(request.url).searchParams
  expect(new Date(query.get('to')!).getTime() - new Date(query.get('from')!).getTime()).toBe(7 * 86400000)
  expect(query.has('command_id')).toBe(false); expect(await request.text()).toBe('')
  expect(a.calls.filter(call => /^(PUT|POST|DELETE)/.test(call))).toEqual([])
})
it('changing the period fetches its own report', async () => {
  const requests: URL[] = []
  const replies: ((response: Response) => void)[] = []
  const a = await open((request: Request) => {
    requests.push(new URL(request.url))
    if (requests.length === 1) return Response.json(report())
    return new Promise<Response>(resolve => { replies.push(resolve) })
  })
  await until(() => table('By provider') !== undefined)
  select('30d'); await until(() => replies.length === 1)
  select('month'); await until(() => replies.length === 2)
  expect(a.text()).toContain('Loading usage…'); expect(table('By provider')).toBeUndefined()
  const end = '2026-10-21T12:00:00.000Z'
  expect(requests[1].searchParams.get('from')).toBe('2026-09-21T12:00:00.000Z')
  expect(requests[2].searchParams.get('from')).toBe(new Date(2026, 9, 1).toISOString())
  expect(requests[2].searchParams.get('to')).toBe(end)
  await act(async () => replies[1](Response.json(holding({ by_provider: [provider('new', 'Month')] }))))
  await until(() => a.text().includes('MiniMax (Month)'))
  await act(async () => replies[0](Response.json(holding({ by_provider: [provider('old', 'Old')] }))))
  expect(a.text()).not.toContain('MiniMax (Old)')
  expect(a.queryClient.getQueryCache().findAll({ queryKey: usageKeys.all() })).toHaveLength(3)
})
it('says what each project used, largest first, and opens the ones that are still there', async () => {
  const a = await open(holding({ project_turns: projectTurns }))
  await until(() => rows('By project')[1]?.includes('(removed)') === true)
  const [first, removed] = rows('By project')
  expect(document.querySelector('a[href="/projects/p1"]')).not.toBeNull()
  // The project's name now, not the one its last turn was recorded under.
  expect(first).not.toContain('An older name')
  expect(first).toContain('1.2M tokens'); expect(first).toContain('1 turn gave no numbers'); expect(first).toContain('on your subscription')
  // None of its turns gave numbers, which is not the same as zero.
  expect(removed).toBe('Shop (removed)–2 turns · 2 turns gave no numbers · account unknown')
  expect(document.querySelector('a[href="/projects/gone"]')).toBeNull()
  expect(rows('By agent and model')[0]).toContain('4 on your subscription, 2 on an unknown account')
  expect(rows('By what the session was for')[0]).toContain('Executors')
  expect(a.text()).toContain('Counted since')
  expect(document.querySelector('[data-usage-cost]')).toBeNull()
})
it('an AYLUL request that gave no numbers is not a zero', async () => {
  await open(); await until(() => table('By model') !== undefined)
  const cells = [...table('By model').querySelectorAll('tbody tr:last-child td')].map(cell => cell.textContent)
  expect(cells).toEqual(['gone', '11 turn gave no numbers', '–', '–', '–', '–'])
})
it('provider snapshots and labelled keys stay distinct', async () => {
  const a = await open(); await until(() => table('By provider') !== undefined)
  expect([...table('By provider').querySelectorAll('tbody tr')].map(row => row.querySelector('th')?.textContent)).toEqual(['MiniMax (Work)', 'MiniMax (Home)'])
  expect(a.calls).not.toContain('GET /api/aylul/providers')
})
it('provider bars compare total tokens', async () => {
  await open(); await until(() => document.querySelector('[role="meter"]') !== null)
  const meters = [...document.querySelectorAll<HTMLElement>('[role="meter"]')]
  expect(meters.map(meter => meter.getAttribute('aria-valuenow'))).toEqual(['1000', '500'])
  expect(meters.map(meter => meter.getAttribute('aria-valuemax'))).toEqual(['1000', '1000'])
  expect(meters.map(meter => (meter.firstElementChild as HTMLElement).style.width)).toEqual(['100%', '50%'])
  app!.unmount(); app = null
  await open(holding({ by_provider: [provider('zero', 'Zero', 0, 0)] }))
  await until(() => document.querySelector('[role="meter"]') !== null)
  expect(document.querySelector('[role="meter"]')?.getAttribute('aria-valuemax')).toBe('1')
  expect(document.querySelector<HTMLElement>('[role="meter"] > *')?.style.width).toBe('0%')
})
it('model rows include their provider', async () => {
  await open(); await until(() => table('By model') !== undefined)
  const models = [...table('By model').querySelectorAll('tbody tr')]
  expect(models).toHaveLength(3)
  expect(models[0].textContent).toContain('MiniMax (Work)'); expect(models[1].textContent).toContain('MiniMax (Home)')
  expect(models[2].textContent).toContain('gone')
})
it('unknown charges are not zero', async () => {
  await open(holding({ by_provider: [provider('null', 'Null'), { ...provider('zero', 'Zero'), cost: 0, currency: 'USD' },
    { ...provider('usd', 'Usd'), cost: 0.25, currency: 'USD' }, { ...provider('missing', 'Missing'), cost: 1, currency: null },
    { ...provider('eur', 'Eur'), cost: 2, currency: 'EUR' }] }))
  await until(() => table('By provider') !== undefined)
  const costs = [...table('By provider').querySelectorAll('tbody tr')].map(row => row.querySelector('[data-usage-cost]')?.textContent)
  expect(costs).toEqual(['–', '0 USD', '0.25 USD', '–', '2 EUR'])
  expect(table('By provider').querySelector('tfoot')).toBeNull()
})
it('empty and failed usage are distinct', async () => {
  let fail = true
  const ranges: string[] = []
  const a = await open((request: Request) => { ranges.push(request.url); return fail ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Usage unavailable.' }, { status: 500 }) : Response.json(holding({})) })
  await until(() => a.text().includes('Usage unavailable.'))
  expect(a.text()).not.toContain('used nothing in this period')
  fail = false; act(() => a.button('Retry')!.click())
  await until(() => a.text().includes('used nothing in this period'))
  expect(a.text()).toContain('No project ran a turn in this period.')
  expect(ranges[1]).toBe(ranges[0])
})
it('numbers already read stay when they cannot be read again', async () => {
  let fail = false
  const a = await open(() => fail ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Usage unavailable.' }, { status: 500 }) : Response.json(report()))
  await until(() => table('By provider') !== undefined)
  fail = true
  await act(async () => { await a.queryClient.refetchQueries({ queryKey: usageKeys.all() }) })
  await until(() => a.text().includes('Usage unavailable.'))
  expect(table('By provider').textContent).toContain('MiniMax (Work)')
})
it('a refused period is shown without invented rows', async () => {
  const a = await open(() => Response.json({ code: 'PROFILE_INVALID', message: 'Invalid period.' }, { status: 400 }))
  await until(() => a.text().includes('Invalid period.'))
  expect(table('By provider')).toBeUndefined()
})
