import { expect, it } from 'vitest'
import { toAddress } from './address'

it('goes to an address and searches for anything else', () => {
  expect(toAddress('localhost:5173/login')).toBe('http://localhost:5173/login')
  expect(toAddress('127.0.0.1:8080')).toBe('http://127.0.0.1:8080')
  expect(toAddress(' example.com/a?b=1 ')).toBe('https://example.com/a?b=1')
  expect(toAddress('https://example.com')).toBe('https://example.com')
  expect(toAddress('how to centre a div')).toBe('https://duckduckgo.com/?q=how%20to%20centre%20a%20div')
  expect(toAddress('tailwind')).toBe('https://duckduckgo.com/?q=tailwind')
  expect(toAddress('javascript:alert(1)')).toMatch(/^https:\/\/duckduckgo\.com/)
  expect(toAddress('  ')).toBeNull()
})
