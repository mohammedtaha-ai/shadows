// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, type ReactNode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'
import { savePersonAnswer } from '@/api/person'
import { I18nProvider } from '@/i18n'
import { OperationsEditor } from './operations-editor'
import { WriterName } from './names'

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

const content = { openapi: '3.1.0', paths: { '/login': { post: { 'x-shadows-operation-id': 'op-1', description: 'Sign in' } } } }

it('agreements: the operations editor and writer are Arabic, with paths left-to-right', async () => {
  const screen = <>
    <OperationsEditor value={content} readOnly={false} onValidity={() => {}} onChange={() => {}} />
    <WriterName writer={{ kind: 'Person' } as never} />
  </>
  await mount(screen, 'ar')
  expect(labels()).toContain('عمليات HTTP')
  expect(labels()).toContain('وصف post /login')
  expect(labels()).toContain('طريقة العملية الجديدة')
  expect(text()).toContain('إزالة العملية')
  expect(text()).toContain('أنت')
  expect(document.querySelector('strong bdi[dir="ltr"]')?.textContent).toBe('POST /login')
  act(() => root?.unmount()); host?.remove()
  await mount(screen, 'en')
  expect(labels()).toContain('HTTP operations')
  expect(labels()).toContain('post /login description')
  expect(text()).toContain('Remove operation')
  expect(text()).toContain('You')
})
