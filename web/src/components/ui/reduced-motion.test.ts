// Someone who asks their system for less movement gets none, whoever wrote the class: one rule in
// index.css covers every element. A test page applies no media query, so the rule is read here.

/// <reference types="node" />
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { expect, it } from 'vitest'

const css = readFileSync(path.resolve(import.meta.dirname, '../../index.css'), 'utf8').replace(/\r\n/g, '\n')

it('stops every spinner, slide and gliding scroll of a person who asked for less movement', () => {
  const [, selector, body] = /@media \(prefers-reduced-motion: reduce\) \{\s*([^{]+)\{([^}]*)\}/.exec(css) ?? []
  expect(selector?.split(',').map(part => part.trim())).toEqual(expect.arrayContaining(['*', '::before', '::after']))
  const rules = Object.fromEntries((body ?? '').split(';').map(line => line.split(':').map(part => part.trim())).filter(line => line.length === 2))
  // Without `!important` a component's own utility would win and go on moving.
  expect(rules).toMatchObject({
    'animation-iteration-count': '1 !important',
    'scroll-behavior': 'auto !important',
  })
  for (const name of ['animation-duration', 'transition-duration']) {
    const [value, important] = (rules[name] ?? '').split(' ')
    expect(parseFloat(value ?? ''), name).toBeLessThanOrEqual(1)
    expect(value, name).toMatch(/ms$/)
    expect(important, name).toBe('!important')
  }
})
