// @vitest-environment happy-dom
import { typeInto } from '@/test/test-app'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'
import { savePersonAnswer } from '@/api/person'
import { I18nProvider } from '@/i18n'
import { HakimReview } from './hakim-review'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
let root: Root
afterEach(() => { act(() => root.unmount()); document.body.replaceChildren(); localStorage.clear() })
const button = (label: string) => Array.from(document.querySelectorAll('button')).find(b => b.textContent!.includes(label))!
const press = (label: string) => act(() => button(label).click())
const input = (i: number) => document.querySelectorAll('input')[i]!
function choose(i: number, value: string) {
  const field = document.querySelectorAll('select')[i]!
  act(() => { field.value = value; field.dispatchEvent(new Event('change', { bubbles: true })) })
}
async function mount() {
  const client = new QueryClient()
  await savePersonAnswer(client, { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null })
  root = createRoot(document.body.appendChild(document.createElement('div')))
  return (projectId: string, linked = true) => {
    act(() => root.render(<QueryClientProvider client={client}><I18nProvider>
      <HakimReview key={projectId} projectId={projectId} outcomes={linked ? [{outcome_id: 'a', title: 'Order'}] : []} />
    </I18nProvider></QueryClientProvider>))
  }
}

it('keeps verdicts separate across projects and revisions, including after clearing a newer verdict', async () => {
  const render = await mount()
  render('one')
  press('Hakim review')
  for (const rev of ['first', 'second']) {
    typeInto(input(0), rev)
    choose(2, '2')
    expect(button('Save review').disabled).toBe(true)
    typeInto(input(2), rev + '-proof')
    press('Save review')
  }
  press('Clear verdict')
  press('Confirm removal')
  expect(input(2).value).toBe('')
  expect(document.body.textContent).toContain('different revision')
  typeInto(input(0), 'first')
  expect(input(2).value).toBe('first-proof')
  render('two')
  press('Hakim review')
  typeInto(input(0), 'first')
  expect(input(2).value).toBe('')
})

it('only offers a manual maturity level for a linked outcome and blocks saving if the link disappears', async () => {
  const render = await mount()
  render('one')
  press('Hakim review')
  typeInto(input(0), 'v1')
  typeInto(input(1), 'X010')
  expect(document.querySelectorAll('select')).toHaveLength(4)
  expect(document.body.textContent).not.toContain('Choose a level')
  choose(0, 'a')
  typeInto(input(1), 'X010')
  choose(2, '1')
  typeInto(input(2), 'user-session-1')
  expect(button('Save review').disabled).toBe(true)
  choose(3, '7')
  expect(button('Save review').disabled).toBe(false)
  render('one', false)
  expect(button('Save review').closest('fieldset')?.disabled).toBe(true)
  press('Discard draft')
  expect(document.querySelector('select')?.disabled).toBe(false)
  expect(Object.keys(localStorage).filter(key => key.startsWith('shadows.hakim.'))).toEqual([])
})

it('does not silently overwrite a corrupt review', async () => {
  const render = await mount()
  localStorage.setItem('shadows.hakim.v1.["one",""]', 'broken')
  render('one')
  press('Hakim review')
  expect(document.querySelector('[role=alert]')?.textContent).toContain('unavailable')
  expect(localStorage.getItem('shadows.hakim.v1.["one",""]')).toBe('broken')
})

it('keeps blocking evidence visible outside the filter and excludes prior revision references', async () => {
  const render = await mount()
  render('one')
  press('Hakim review')
  typeInto(input(0), 'r1')
  choose(2, '3')
  typeInto(input(2), 'failure-log')
  press('Save review')
  typeInto(input(1), 'Q002')
  expect(button('Show blockers').textContent).toContain('1')
  press('Show blockers')
  expect(document.querySelector('h3')?.textContent).toContain('Q001')
  const receipt = () => JSON.parse(document.querySelector<HTMLTextAreaElement>('textarea[readonly]')!.value)
  expect(receipt().blockers).toEqual(['Q001'])
  expect(receipt().unchecked).toHaveLength(331)
  typeInto(input(0), 'r2')
  expect(receipt().stale).toEqual(['Q001'])
  expect(receipt().entries).toEqual([])
  expect(JSON.stringify(receipt())).not.toContain('failure-log')
})

it('preserves a conflicting draft until cancellation then reads the other window', async () => {
  const render = await mount()
  render('one')
  press('Hakim review')
  typeInto(input(0), 'r1')
  choose(2, '1')
  typeInto(input(2), 'mine')
  const key = 'shadows.hakim.v1.["one",""]'
  const entry = {state: 3, revision: 'r1', ref: 'other', level: null, time: new Date().toISOString()}
  localStorage.setItem(key, JSON.stringify({'Q001/r1': entry}))
  act(() => { window.dispatchEvent(new StorageEvent('storage', { key })) })
  press('Save review')
  expect(document.body.textContent).toContain('Another window')
  expect(input(2).value).toBe('mine')
  press('Cancel')
  expect(input(2).value).toBe('other')
})
