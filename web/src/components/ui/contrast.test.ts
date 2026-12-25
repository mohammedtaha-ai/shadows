// Every pair of colours a person has to tell apart, worked out from index.css itself in both
// themes: a token changed there cannot quietly make a row, a badge, a field or the focus ring
// hard to see. The limits are WCAG 2.2's: 4.5 for text, 3 for a control's edge, a mark that
// carries meaning and the focus ring.

/// <reference types="node" />
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { describe, expect, it } from 'vitest'

const css = readFileSync(path.resolve(import.meta.dirname, '../../index.css'), 'utf8')
  .replace(/\r\n/g, '\n')
  .replace(/\/\*[\s\S]*?\*\//g, '')

type Rgb = readonly [number, number, number]
type Theme = 'dark' | 'light'

/** The custom properties of each block whose selector is exactly `selector`. */
function tokens(selector: string): Map<string, string> {
  const found = new Map<string, string>()
  for (const [, head = '', body = ''] of css.matchAll(/(?:^|\n)([^\n{}]+) \{\n([^{}]*)\}/g)) {
    if (head.trim() !== selector) continue
    for (const [, name = '', value = ''] of body.matchAll(/(--[\w-]+):\s*([^;]+);/g)) found.set(name, value.trim())
  }
  return found
}

const dark = tokens(':root')
const themes: Record<Theme, Map<string, string>> = {
  dark,
  light: new Map([...dark, ...tokens('html[data-theme="light"]')]),
}

function rgb(value: string | undefined, theme: Theme): Rgb {
  const name = /^var\((--[\w-]+)\)$/.exec(value ?? '')?.[1]
  if (name !== undefined) return rgb(themes[theme].get(name), theme)
  const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(value ?? '')
  if (hex === null) throw new Error(`index.css gives no plain colour here: ${value}`)
  return [parseInt(hex[1]!, 16), parseInt(hex[2]!, 16), parseInt(hex[3]!, 16)]
}

const over = (top: Rgb, strength: number, under: Rgb): Rgb => [
  top[0] * strength + under[0] * (1 - strength),
  top[1] * strength + under[1] * (1 - strength),
  top[2] * strength + under[2] * (1 - strength),
]

/** `card`, `success/15 on card`: a surface, or washes over it, as the utilities name them. */
function paint(words: string, theme: Theme): Rgb {
  const [top = '', under] = words.split(/ on (.*)/)
  const [name = '', strength = '100'] = top.split('/')
  const colour = rgb(`var(--${name})`, theme)
  return under === undefined ? colour : over(colour, Number(strength) / 100, paint(under, theme))
}

function luminance(colour: Rgb): number {
  const [r, g, b] = colour.map(part => {
    const unit = part / 255
    return unit <= 0.04045 ? unit / 12.92 : ((unit + 0.055) / 1.055) ** 2.4
  }) as [number, number, number]
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(a: Rgb, b: Rgb): number {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y) as [number, number]
  return (high + 0.05) / (low + 0.05)
}

/** The pairs under `least`, with what each one measures. */
function tooClose(theme: Theme, least: number, pairs: [front: string, backs: string[]][]): string[] {
  return pairs.flatMap(([front, backs]) => backs.flatMap(back => {
    const behind = paint(back, theme)
    const ratio = contrast(paint(`${front} on ${back}`, theme), behind)
    return ratio < least ? [`${front} on ${back}: ${ratio.toFixed(2)}`] : []
  }))
}

const PAGE = ['background', 'sidebar', 'card', 'muted', 'popover']
/** The open row of a list, and a row under the pointer. */
const ROWS = ['accent', 'sidebar-selected', 'foreground/6 on sidebar', 'foreground/8 on sidebar']

describe.each(['dark', 'light'] as const)('the %s theme', theme => {
  it('keeps text readable on the page and on a selected row', () => {
    expect(tooClose(theme, 4.5, [
      ['foreground', [...PAGE, ...ROWS]],
      ['accent-foreground', ['accent', 'sidebar-selected']],
      ['muted-foreground', [...PAGE, ...ROWS]],
      ['faint-foreground', [...PAGE, ...ROWS, 'input-background']],
      ['accent-line', [...PAGE, ...ROWS]],
      ['warning', [...PAGE, ...ROWS]],
      ['destructive-foreground', [...PAGE, ...ROWS]],
      ['success', PAGE],
      ['destructive', ['background', 'sidebar', 'card']],
      ['destructive/90', ['card']],
      ['primary-foreground', ['primary', 'primary/80 on background', 'primary/80 on card', 'accent-line']],
      ['background', ['foreground']],
    ])).toEqual([])
  })

  it('keeps a badge readable on its own wash', () => {
    const under = ['background', 'sidebar', 'card']
    const wash = (name: string, strengths: number[], surfaces = under) =>
      strengths.flatMap(strength => surfaces.map(surface => `${name}/${strength} on ${surface}`))
    expect(tooClose(theme, 4.5, [
      ['success', wash('success', [10, 15])],
      ['warning', [...wash('warning', [10, 15]), ...wash('warning', [15], ROWS)]],
      ['accent-line', wash('accent-line', [10, 15])],
      ['foreground', [...wash('success', [15]), ...wash('destructive', [15]), ...wash('accent-line', [15, 20])]],
      ['muted-foreground', [...wash('destructive', [10]), ...wash('warning', [10])]],
      ['destructive-foreground', wash('destructive', [10, 15, 20, 25])],
    ])).toEqual([])
  })

  it('keeps the highlighted item of a menu readable', () => {
    expect(tooClose(theme, 4.5, [
      ['accent-foreground', ['foreground/14 on popover']],
      ['destructive-foreground', ['foreground/14 on popover']],
    ])).toEqual([])
  })

  it('shows where a field and the message box end', () => {
    // The message box is a raised surface; its edge is read from the rule that draws it.
    const edge = /\n\[data-composer-input\] \{\n\s*border-color: var\(--([\w-]+)\);/.exec(css)?.[1]
    expect(edge, 'index.css draws the edge of the message box').toBeDefined()
    expect(tooClose(theme, 3, [
      ['input', ['background', 'card', 'sidebar', 'popover', 'input-background']],
      [edge!, ['background', 'popover']],
    ])).toEqual([])
  })

  it('shows the focus ring against what it surrounds and what it sits on', () => {
    // The components ask for the ring at half strength; one rule in index.css draws it whole.
    const whole = /\n\[class\*="ring-ring\/"\]:focus-within \{\n\s*--tw-ring-color: var\(--ring\);/.test(css)
    const ring = whole ? 'ring' : 'ring/50'
    expect(tooClose(theme, 3, [
      [ring, [...PAGE, ...ROWS, 'primary', 'input-background']],
      ['sidebar-ring', ['sidebar', ...ROWS]],
    ])).toEqual([])
  })

  it('shows the marks that carry a state', () => {
    expect(tooClose(theme, 3, [
      ['success', [...PAGE, ...ROWS]],
      ['destructive', PAGE],
      ['accent-line', ['foreground/14 on popover']],
    ])).toEqual([])
  })
})
