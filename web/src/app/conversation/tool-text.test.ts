import { describe, expect, it } from 'vitest'
import { toolText } from './tool-text'

describe('toolText', () => {
  it('an unknown Shadows tool never shows its mcp__ prefix', () => {
    expect(toolText('mcp__shadows__brand_new')).toBe('Used Shadows: brand_new')
    expect(toolText('mcp__shadows__constructor')).toBe('Used Shadows: constructor')
  })
  it('another tool keeps its title', () => {
    expect(toolText('Read file')).toBe('Read file')
  })
})
