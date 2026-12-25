import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import { openPoint } from './open-point-words'

/** What Core puts in the holes of its sentences; every other hole takes a name. */
const HOLES: readonly [RegExp, string][] = [
  [/^\{directions\}|^\{\}(?= screens)/, '2'], [/\{name\}/, 'users'], [/\{verb\}/, 'reads'],
  [/\{\}(?= scheme)/, 'dark'], [/\{\}(?=:1)/, '3.2'], [/\{\w*\}/g, 'orders'],
]

it('says in Arabic every open point that Core writes', () => {
  const read = (file: string) => readFileSync(new URL(`../../../../crates/core-design/src/${file}`, import.meta.url), 'utf8')
  const rules = read('map_rules.rs')
  const source = read('analysis.rs') + rules.slice(rules.indexOf('pub fn drift('))
  const points = [...source.replace(/\\\r?\n\s*/g, '').matchAll(/"((?:no |\{\w*\}:? )[^"]+)"/g)].map(([, text]) => text!)
    // The summary of an area is a count and a name, not a sentence.
    .filter(text => (text.replace(/\{\w*\}/g, '').match(/[a-z]+/g) ?? []).length >= 2)
    .map(text => HOLES.reduce((filled, [hole, by]) => filled.replace(hole, by), text))
  expect(points.length).toBeGreaterThan(20)
  expect(points.filter(point => openPoint('ar', point) === point)).toEqual([])
})
