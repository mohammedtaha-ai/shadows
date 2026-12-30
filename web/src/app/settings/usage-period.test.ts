import { expect, it } from 'vitest'
import { usageRange } from './usage-period'

it('a period begins at a local midnight, today among its days', () => {
  const now = new Date(2026, 9, 21, 15, 30)
  const range = (period: '7d' | '30d' | 'month') => usageRange(period, now)
  expect(range('7d')).toEqual({ from: new Date(2026, 9, 15).toISOString(), to: now.toISOString() })
  expect(range('30d').from).toBe(new Date(2026, 8, 22).toISOString())
  expect(range('month').from).toBe(new Date(2026, 9, 1).toISOString())
  // At the very midnight a period still has a length.
  const boundary = new Date(2026, 9, 1)
  expect(usageRange('month', boundary)).toEqual({ from: boundary.toISOString(), to: new Date(boundary.getTime() + 1).toISOString() })
})
