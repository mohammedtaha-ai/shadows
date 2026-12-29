import { expect, it } from 'vitest'
import { CHARACTER_COLORS, DEFAULT_COLOR, colorOf } from './character-colors'
it('an unknown or missing id reads as purple', () => {
  for (const id of ['red', 'teal', '', null, undefined]) expect(colorOf(id)).toBe(colorOf(DEFAULT_COLOR))
  for (const color of CHARACTER_COLORS) expect(colorOf(color.id)).toBe(color)
})
