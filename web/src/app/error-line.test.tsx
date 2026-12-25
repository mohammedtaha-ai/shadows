// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'
import { ApiError } from '@/api/error'
import { savePersonAnswer } from '@/api/person'
import { I18nProvider } from '@/i18n'
import { ErrorLine } from './error-line'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let unmount = () => {}
afterEach(() => { unmount() })

async function alertFor(error: Error, language: 'ar' | 'en'): Promise<HTMLElement> {
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } })
  await savePersonAnswer(client, { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null })
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  unmount = () => { act(() => root.unmount()); host.remove() }
  await act(async () => {
    root.render(<QueryClientProvider client={client}><I18nProvider><ErrorLine error={error} /></I18nProvider></QueryClientProvider>)
  })
  return host.querySelector<HTMLElement>('[role="alert"]')!
}

const locked = new ApiError({ kind: 'daemon', status: 409, code: 'HARNESS_LOCKED' }, 'the thread already ran a turn on its harness')

it('says what failed in Arabic first, and the daemon’s own text after it as the original, left to right', async () => {
  const alert = await alertFor(locked, 'ar')
  expect(alert.textContent).toBe(
    'لا يمكن تغيير الوكيل بعد أن بدأت المحادثة.النص الأصلي: HARNESS_LOCKED the thread already ran a turn on its harness')
  expect([...alert.querySelectorAll('bdi[dir="ltr"]')].map(run => run.textContent))
    .toEqual(['HARNESS_LOCKED', 'the thread already ran a turn on its harness'])
})

it('keeps the daemon’s sentence as the message on an English page', async () => {
  expect((await alertFor(locked, 'en')).textContent).toBe('HARNESS_LOCKEDthe thread already ran a turn on its harness')
})

it('claims no more than it knows of a failure without a sentence of its own', async () => {
  const unknown = new ApiError({ kind: 'daemon', status: 500, code: 'PROCESS_TERMINATED' }, 'the process ended')
  expect((await alertFor(unknown, 'ar')).textContent).toMatch(/^ردّت خدمة Shadows بخطأ\./)
})

it.each([
  ['ar', 'للمهمة محاولة لم تنتهِ بعد.النص الأصلي: the task already has an attempt that can still write'],
  ['en', 'the task already has an attempt that can still write'],
] as const)('reads a refused run’s own reason, never its raw answer (%s)', async (language, text) => {
  const body = JSON.stringify({ code: 'task_busy', reason: 'the task already has an attempt that can still write' })
  const refused = new ApiError({ kind: 'http', status: 409, body }, `HTTP 409: ${body}`)
  expect((await alertFor(refused, language)).textContent).toBe(text)
})

it('shows a message the page already wrote in Arabic as the message itself', async () => {
  expect((await alertFor(new Error('راجع التغييرات أولًا'), 'ar')).textContent).toBe('راجع التغييرات أولًا')
})
