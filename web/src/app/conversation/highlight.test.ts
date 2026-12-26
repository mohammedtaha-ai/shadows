import { expect, it } from 'vitest'
import { codeHighlighter } from './highlight'

const themes = codeHighlighter.getThemes()
type Result = NonNullable<ReturnType<typeof codeHighlighter.highlight>>
const colour = (code: string) => new Promise<Result>(resolve => {
  const now = codeHighlighter.highlight({ code, language: 'ts', themes }, resolve)
  if (now) resolve(now)
})
const shown = (result: Result) => result.tokens.map(line => line.map(token => token.content).join('')).join('\n')

it('shows each block its own code, also when two look alike at both ends and while one grows', async () => {
  const around = (middle: string) => `// ${'a'.repeat(120)}\n${middle}\n// ${'z'.repeat(120)}`
  const one = around('const one = 1'), two = around('const two = 2')
  expect(shown(await colour(one))).toBe(one)
  expect(shown(await colour(two))).toBe(two)
  // A comment left open before a finished line stays open for the lines that arrive later.
  const start = 'const a = 1\n/* open\nstill'
  const grown = `${start} inside\nconst b = 2`
  await colour(start)
  const result = await colour(grown)
  expect(shown(result)).toBe(grown)
  expect(result.tokens[3].map(token => token.htmlStyle)).toEqual(result.tokens[2].map(token => token.htmlStyle))
})
