import { expect, it } from 'vitest'
import type { HarnessInfo } from '@/api/harnesses'
import { claudeHarness, codexHarness } from '@/test/contract-fixtures'
import { usageNote } from './usage-note'

const NOW = 1_800_000_000
const DAY = 86_400
type Limits = NonNullable<HarnessInfo['limits']>
const window = (utilization: number, resets_at: number) => ({ utilization, resets_at }) as NonNullable<Limits['five_hour']>
const limited = (base: HarnessInfo, five_hour: Limits['five_hour'], seven_day: Limits['seven_day']): HarnessInfo =>
  ({ ...base, limits: { ...base.limits, five_hour, seven_day } as Limits })

it('says nothing when no CLI reported a limit', () => {
  expect(usageNote([claudeHarness, codexHarness], NOW, 'en')).toBeNull()
})

it('names the fullest window that has not reset', () => {
  const note = usageNote([
    limited(claudeHarness, window(0.99, NOW - 1), window(0.4, NOW + 3 * DAY)),
    limited(codexHarness, window(0.615, NOW + 2 * DAY), null),
  ], NOW, 'en')
  expect(note).toMatchObject({ label: codexHarness.label, percent: 62 })
  expect(note?.when).toBe(new Date((NOW + 2 * DAY) * 1000).toLocaleString('en', { weekday: 'short' }))
})

it('gives the hour when it resets within a day', () => {
  const note = usageNote([limited(claudeHarness, window(0.1, NOW + 60), null)], NOW, 'en')
  expect(note?.when).toMatch(/\d:\d\d/)
})
