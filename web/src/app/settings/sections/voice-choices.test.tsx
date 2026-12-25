// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { speechQuery } from '@/api/speech'
import { I18nProvider } from '@/i18n'
import { localProvider, speechOf } from '@/test/speech-fixtures'
import { VoiceChoices } from './voice-choices'

const left: (() => void)[] = []
beforeEach(() => vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true))
afterEach(() => {
  for (const leave of left.splice(0)) leave()
  localStorage.clear()
  vi.unstubAllGlobals()
})

async function open() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity } } })
  await client.fetchQuery({ queryKey: speechQuery.queryKey, queryFn: () => speechOf(localProvider) })
  const container = document.createElement('div')
  const root = createRoot(container)
  await act(async () => root.render(<QueryClientProvider client={client}><I18nProvider><VoiceChoices /></I18nProvider></QueryClientProvider>))
  left.push(() => act(() => root.unmount()))
  return container
}

it('offers three seconds first, and keeps the pause the person chose', async () => {
  const pause = (await open()).querySelector('select')!
  expect(pause.selectedOptions[0]!.textContent).toBe('3 seconds of quiet')
  await act(async () => {
    pause.value = '8'
    pause.dispatchEvent(new Event('change', { bubbles: true }))
  })
  expect((await open()).querySelector('select')!.selectedOptions[0]!.textContent).toBe('8 seconds of quiet')
})

it('offers no reading of replies on a device without a voice, and says why', async () => {
  const page = await open()
  expect(page.querySelector<HTMLInputElement>('[role=switch]')!.disabled).toBe(true)
  expect(page.textContent).toContain('This device has no voice installed.')
})
