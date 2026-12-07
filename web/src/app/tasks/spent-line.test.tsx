import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { SpentLine } from '../spent-line'

it('formats token categories, tool calls and recorded durations', () => {
  const text = renderToStaticMarkup(<SpentLine spent={{ tokens: {
    output: 107_500, input: 600, cache_read: 400_000, cache_write: 0,
  }, tool_calls: 1 }} work={292} checkWait={0} check={11} />)
  expect(text).toContain('107.5k out · 600 in · 400k cache read · 0 cache write · 1 tool call')
  expect(text).toContain('4m 52s work · checks waited 0s, ran 11s')
})

it('shows unknown measurements and leaves out missing durations', () => {
  const text = renderToStaticMarkup(<SpentLine spent={{ tokens: null, tool_calls: null }}
    work={null} checkWait={null} check={null} partial />)
  expect(text).toContain('Tokens unknown · Tool calls unknown · so far')
  expect(text).not.toContain('work')
  expect(text).not.toContain('checks')
})
