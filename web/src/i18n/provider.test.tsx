// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, useEffect, useState, type ReactNode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'
import { savePersonAnswer } from '@/api/person'
import { defineMessages } from './messages'
import { Ltr } from './ltr'
import { I18nProvider } from './provider'
import { useLocale } from './context'
import { useMessages } from './use-messages'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const catalog = defineMessages({
  en: { hello: 'Hello {name}', empty: 'Only English', gone: '{missing} stays' },
  ar: { hello: 'مرحبا {name}', empty: '', gone: '{missing} stays' },
})

let root: Root | null = null
let host: HTMLElement | null = null
afterEach(() => {
  act(() => root?.unmount())
  host?.remove(); root = null; host = null
  document.documentElement.removeAttribute('lang'); document.documentElement.removeAttribute('dir')
})

/** Mounts the node over a saved person with the given language. */
async function mount(node: ReactNode, language: string | null = null): Promise<void> {
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } })
  await savePersonAnswer(client, { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null })
  host = document.createElement('div'); document.body.append(host)
  root = createRoot(host)
  await act(async () => { root!.render(<QueryClientProvider client={client}>{node}</QueryClientProvider>) })
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
}

function Text({ k, values }: { k: 'hello' | 'empty' | 'gone'; values?: Record<string, string> }) {
  const t = useMessages(catalog)
  return <p>{t(k, values)}</p>
}

it('sets lang and dir from the saved language', async () => {
  await mount(<I18nProvider><span /></I18nProvider>, 'ar')
  expect(document.documentElement.lang).toBe('ar')
  expect(document.documentElement.dir).toBe('rtl')
})

it('uses en and ltr with no language', async () => {
  await mount(<I18nProvider><span /></I18nProvider>, null)
  expect(document.documentElement.lang).toBe('en')
  expect(document.documentElement.dir).toBe('ltr')
})

it('returns English with placeholders filled when no provider is mounted', async () => {
  await mount(<><Text k="hello" values={{ name: 'Sam' }} /><Text k="gone" /></>)
  expect(host!.textContent).toBe('Hello Sam{missing} stays')
})

it('returns Arabic under an ar provider and English for an empty entry', async () => {
  await mount(<I18nProvider><Text k="hello" values={{ name: 'سام' }} /><Text k="empty" /></I18nProvider>, 'ar')
  expect(host!.textContent).toBe('مرحبا سامOnly English')
})

it('keeps component state when the locale changes', async () => {
  let setPreview: (locale: 'ar' | 'en' | null) => void = () => {}
  function Probe() {
    const [count, setCount] = useState(0)
    const { preview } = useLocale()
    useEffect(() => { setPreview = preview }, [preview])
    return <button onClick={() => setCount(count + 1)}>{count}</button>
  }
  await mount(<I18nProvider><Probe /></I18nProvider>, 'en')
  const button = host!.querySelector('button')!
  act(() => button.click())
  expect(button.textContent).toBe('1')
  act(() => setPreview('ar'))
  expect(document.documentElement.dir).toBe('rtl')
  expect(host!.querySelector('button')).toBe(button)
  expect(button.textContent).toBe('1')
  act(() => setPreview(null))
  expect(document.documentElement.dir).toBe('ltr')
})

it('Ltr isolates its children left to right', async () => {
  await mount(<I18nProvider><Ltr>/src/app.ts</Ltr></I18nProvider>, 'ar')
  const el = host!.querySelector('bdi')!
  expect(el.getAttribute('dir')).toBe('ltr')
  expect(el.textContent).toBe('/src/app.ts')
})
