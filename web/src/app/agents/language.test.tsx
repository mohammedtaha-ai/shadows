// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, type ReactNode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'
import { savePersonAnswer } from '@/api/person'
import { I18nProvider } from '@/i18n'
import { ColorSwatches } from './color-swatches'
import { DeleteAgent } from './agent-settings'
import { OutfitPicker } from './outfit-picker'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let root: Root | null = null
let host: HTMLElement | null = null
afterEach(() => { act(() => root?.unmount()); host?.remove(); root = null; host = null })

/** Mounts the node under the real provider over a saved person with the given language. */
async function mount(node: ReactNode, language: 'ar' | 'en') {
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } })
  await savePersonAnswer(client, { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null })
  host = document.createElement('div'); document.body.append(host)
  root = createRoot(host)
  await act(async () => { root!.render(<QueryClientProvider client={client}><I18nProvider>{node}</I18nProvider></QueryClientProvider>) })
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
}
const labels = () => [...document.querySelectorAll('[aria-label]')].map(element => element.getAttribute('aria-label'))
const text = () => document.body.textContent ?? ''

it('agents: the outfit, colour and delete parts are Arabic under ar and unchanged under en', async () => {
  const screen = <>
    <OutfitPicker value="default" onChange={() => {}} />
    <ColorSwatches value="purple" onChange={() => {}} />
    <DeleteAgent slug="my-agent" name="MyAgent" onDone={() => {}} />
  </>
  await mount(screen, 'ar')
  expect(labels()).toContain('الزيّ')
  expect(labels()).toContain('لون الشخصية')
  expect(labels()).toContain('بنفسجي')
  expect(labels()).toContain('تاج')
  expect(text()).toContain('حذف')
  expect(text()).not.toContain('Delete')
  act(() => root?.unmount()); host?.remove()
  await mount(screen, 'en')
  expect(labels()).toContain('Outfit')
  expect(labels()).toContain('Character colour')
  expect(labels()).toContain('Purple')
  expect(labels()).toContain('Crown')
  expect(text()).toContain('Delete')
})

it('agents: the slug in the delete text stays left-to-right under ar', async () => {
  await mount(<DeleteAgent slug="my-agent" name="MyAgent" onDone={() => {}} />, 'ar')
  act(() => { [...document.querySelectorAll('button')].find(button => button.textContent?.includes('حذف'))?.click() })
  const group = document.querySelector('[role="group"]')
  expect(group?.getAttribute('aria-label')).toBe('حذف MyAgent؟')
  const slug = group?.querySelector('bdi[dir="ltr"] code')
  expect(slug?.textContent).toBe('my-agent')
  expect(group?.textContent).toContain('محجوزًا')
})
