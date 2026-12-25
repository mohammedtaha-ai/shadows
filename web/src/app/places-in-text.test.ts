import { describe, expect, it } from 'vitest'
import { inProject } from './open-file'
import { placesIn } from './places-in-text'

const named = (text: string) => placesIn(text).map(({ path, line }) => line === undefined ? path : `${path}#${line}`)

describe('the places a text names', () => {
  it.each([
    ['  --> crates/core/src/main.rs:12:5', ['crates/core/src/main.rs#12']],
    ['at run (web/src/app/a.test.tsx:40:3)', ['web/src/app/a.test.tsx#40']],
    ['src/a.ts(7,2): error TS2322', ['src/a.ts#7']],
    ['main.go:9: undefined', ['main.go#9']],
    ['E:\\shop\\src\\a b.ts and E:\\shop\\src\\cart.ts:3', ['E:\\shop\\src\\cart.ts#3']],
    ['app/(shop)/[id]/page.tsx', ['app/(shop)/[id]/page.tsx']],
    ['عدّل مستندات/قائمة.md ثم احفظ', ['مستندات/قائمة.md']],
    ['https://example.com/a/b.html and example.com/x.js', []],
    ['self.name = v1.2.3; foo.bar()', []],
  ])('%s', (text, places) => { expect(named(text)).toEqual(places) })

  it('reads a long run of letters in a moment', () => {
    const start = performance.now()
    placesIn('a'.repeat(200_000))
    expect(performance.now() - start).toBeLessThan(2000)
  })
})

it.each([
  ['src/a.ts', 'src/a.ts'],
  ['./src\\a.ts', 'src/a.ts'],
  ['e:/Shop/src/a.ts', 'src/a.ts'],
  ['E:\\shop-old\\a.ts', null],
  ['../other/a.ts', null],
  ['/etc/hosts.d', null],
])('a path is named from the project’s folder, or is not one of its files: %s', (path, inside) => {
  expect(inProject('E:\\shop', path)).toBe(inside)
})
