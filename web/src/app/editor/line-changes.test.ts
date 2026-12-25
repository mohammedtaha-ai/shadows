import { expect, it } from 'vitest'
import { lineChanges } from './line-changes'

const numbered = (n: number) => Array.from({ length: n }, (_, index) => `line ${index + 1}`)
const drawn = (before: string, after: string) => lineChanges('a.txt', before, after)
  .map(hunk => [hunk.old_start, hunk.new_start, hunk.lines.map(line => ({ add: '+', remove: '-', context: ' ' })[line.op] + line.text).join('|')])

it('two changes far apart are two hunks, each with its numbers and the lines around it', () => {
  const before = numbered(30)
  const after = [...before]
  after[4] = 'five'
  after.splice(20, 1)
  expect(drawn(before.join('\n'), after.join('\n'))).toEqual([
    [2, 2, ' line 2| line 3| line 4|-line 5|+five| line 6| line 7| line 8'],
    [18, 18, ' line 18| line 19| line 20|-line 21| line 22| line 23| line 24'],
  ])
})

it('a new file is all added, and an equal one has no change', () => {
  expect(drawn('', 'a\nb\n')).toEqual([[1, 1, '+a|+b']])
  expect(drawn('a\nb\n', 'a\nb\n')).toEqual([])
})

it('a text whose every line changed answers in a moment', () => {
  const before = numbered(20_000)
  const start = performance.now()
  const hunks = lineChanges('a.txt', before.join('\n'), before.map(line => `${line}!`).join('\n'))
  expect(performance.now() - start).toBeLessThan(2000)
  expect(hunks[0]!.lines).toHaveLength(40_000)
})
