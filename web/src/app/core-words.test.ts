import { readdirSync, readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import type { AddOn } from '@/api/add-ons'
import { coreWords } from './core-words'

const ASSETS = new URL('../../../crates/core-extensions/assets/', import.meta.url)
const ARABIC = /\p{Script=Arabic}/u

it('says in Arabic what each add-on and each skill that ships with Shadows does', () => {
  const words = coreWords('ar')
  const addOns = JSON.parse(readFileSync(new URL('add-ons.json', ASSETS), 'utf8')) as AddOn[]
  const said = addOns.map(addOn => words.addOn({ ...addOn, settings: addOn.settings ?? [], secrets: addOn.secrets ?? [] }))
    .flatMap(({ id, gives, settings, secrets }) => [[id, gives], ...settings.map(s => [`${id} ${s.id}`, s.label]), ...secrets.map(s => [`${id} ${s.name}`, s.about])])
  const skills = readdirSync(new URL('library/skills/', ASSETS))
    .map(name => [name, words.about({ name, description: 'What it does.', bundled: true })])
  expect([...said, ...skills].filter(([, text]) => !ARABIC.test(text!)).map(([which]) => which)).toEqual([])
})
