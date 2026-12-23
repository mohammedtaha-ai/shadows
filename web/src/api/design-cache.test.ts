import { QueryClient } from '@tanstack/react-query'
import { expect, it } from 'vitest'
import { designKeys, standardsQuery, saveStandardsAnswer } from './design'
import type { EffectiveStandards } from './design'
it('a stale standards read cannot overwrite a saved additions answer', async () => {
  const client = new QueryClient()
  const saved = { additions: null } as EffectiveStandards
  const version = { number: 2 } as NonNullable<EffectiveStandards['additions']>
  let release!: (value: EffectiveStandards) => void
  const pending = client.fetchQuery({ ...standardsQuery('p'), queryFn: () => new Promise<EffectiveStandards>(resolve => { release = resolve }) }).catch(() => undefined)
  await saveStandardsAnswer(client, 'p', saved, version)
  release(saved)
  await pending
  expect(client.getQueryData(designKeys.standards('p'))).toEqual({ ...saved, additions: version })
  client.clear()
})
