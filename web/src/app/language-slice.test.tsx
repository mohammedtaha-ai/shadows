// @vitest-environment happy-dom
//
// Home, the sidebar and the New project dialog in both languages, over the
// real routes and the real person query; a draft survives a switch.

import { act } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import { savePersonAnswer, type Person } from '@/api/person'
import { answers } from '@/test/fake-daemon'
import { FakeSource } from '@/test/fake-event-source'
import { typeInto, until } from '@/test/test-app'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const person: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const project = { id: 'p1', name: 'Mashroo3', slug: 'mashroo3', directory: '/home/dev/mashroo3', assistant: false,
  allowed_modes: { 'claude-code': ['acceptEdits', 'auto'] } }
let unmount: (() => void) | null = null
afterEach(() => { unmount?.(); unmount = null; vi.unstubAllGlobals(); vi.resetModules() })

async function open(language: string, projects: unknown[] = [project], url = '/') {
  const routes: Record<string, unknown> = {
    ...answers({ person: { ...person, language } }),
    'GET /api/projects': projects,
    'GET /api/fs/dirs': { path: '/home/dev', parent: '/home', entries: [{ path: '/home/dev/a', name: 'a', hidden: false }] },
  }
  // The projects are followed on their streams wherever they are listed.
  vi.stubGlobal('EventSource', FakeSource)
  vi.stubGlobal('fetch', async (request: Request) => {
    const answer = routes[`${request.method} ${new URL(request.url).pathname}`]
    if (answer === undefined) return new Response('no such route', { status: 404 })
    return typeof answer === 'function' ? (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
  })
  window.history.replaceState(null, '', url)
  const { I18nProvider } = await import('@/i18n')
  const { router } = await import('@/router')
  const { RouterProvider } = await import('@tanstack/react-router')
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  await savePersonAnswer(client, { ...person, language })
  const host = document.createElement('div'); document.body.append(host)
  const root: Root = createRoot(host)
  unmount = () => { act(() => root.unmount()); host.remove() }
  await act(async () => {
    root.render(<QueryClientProvider client={client}><I18nProvider><RouterProvider router={router} /></I18nProvider></QueryClientProvider>)
  })
  await act(async () => { await router.load() })
  return { client }
}

const text = () => document.body.textContent ?? ''
const byLabel = (label: string) => document.querySelector<HTMLElement>(`[aria-label="${label}"]`)

const placeholder = () => document.querySelector('textarea')?.placeholder

it('shows Home and the sidebar in English', async () => {
  await open('en')
  await until(() => placeholder() === 'Describe a task or ask a question')
  expect(document.querySelector('main h1')?.textContent).toBe('New session')
  expect(text()).toMatch(/Good (morning|afternoon|evening)/)
  for (const row of ['New', 'Search', 'Projects', 'Your library', 'Plugins', 'More']) {
    expect([...document.querySelectorAll('#app-sidebar nav li')].map(item => item.textContent)).toContain(row)
  }
  expect(byLabel('Hide sidebar')).not.toBeNull()
  expect(byLabel('Search sidebar')).not.toBeNull()
  expect(byLabel('New conversation in Mashroo3')).not.toBeNull()
})

it('shows Home in Arabic, right to left', async () => {
  await open('ar')
  await until(() => placeholder() === 'صِف مهمة أو اطرح سؤالًا')
  expect(document.querySelector('main h1')?.textContent).toBe('جلسة جديدة')
  expect(document.documentElement.dir).toBe('rtl')
})

it('shows Projects and the sidebar in Arabic and keeps names and directories as written', async () => {
  await open('ar', [project], '/projects')
  await until(() => text().includes('المشاريع والبنية'))
  expect(text()).toContain('افتح المخطِّط')
  expect(text()).toContain('التصميم والخريطة')
  expect(text()).toContain('Mashroo3')
  expect(text()).toContain('/home/dev/mashroo3')
  expect(document.querySelector('main [dir="ltr"]')?.textContent).toBe('/home/dev/mashroo3')
  expect(byLabel('إخفاء الشريط الجانبي')).not.toBeNull()
  expect(byLabel('البحث في الشريط الجانبي')).not.toBeNull()
  expect(byLabel('محادثة جديدة في Mashroo3')).not.toBeNull()
  expect(document.documentElement.dir).toBe('rtl')
})

it('shows the empty Home in Arabic', async () => {
  await open('ar', [])
  await until(() => text().includes('أنشئ مشروعك الأول'))
  expect(text()).toContain('لا توجد مشاريع بعد.')
})

it('shows the New project dialog in Arabic with paths left to right', async () => {
  await open('ar', [project], '/projects')
  await until(() => text().includes('المشاريع والبنية'))
  const button = [...document.querySelectorAll('button')].find(b => b.textContent?.trim() === 'مشروع جديد')!
  await act(async () => button.click())
  await until(() => byLabel('المجلدات الفرعية') !== null)
  expect(text()).toContain('إنشاء المشروع')
  expect(text()).toContain('إلغاء')
  expect(document.querySelector<HTMLInputElement>('#new-project-folder')!.dir).toBe('ltr')
  await until(() => document.querySelector('[role="dialog"] bdi[dir="ltr"]')?.textContent === '/home/dev')
})

it('keeps a typed name and folder when the language switches', async () => {
  const { client } = await open('en', [project], '/projects')
  await until(() => text().includes('Projects & Architecture'))
  const button = [...document.querySelectorAll('button')].find(b => b.textContent?.trim() === 'New project')!
  await act(async () => button.click())
  await until(() => document.querySelector('#new-project-folder') !== null)
  const folder = () => document.querySelector<HTMLInputElement>('#new-project-folder')!
  const name = () => document.querySelector<HTMLInputElement>('[role="dialog"] input:not(#new-project-folder)')!
  typeInto(name(), 'My draft')
  typeInto(folder(), '/work/draft')
  await act(async () => { await savePersonAnswer(client, { ...person, language: 'ar' }) })
  await until(() => text().includes('إنشاء المشروع'))
  expect(name().value).toBe('My draft')
  expect(folder().value).toBe('/work/draft')
})

it.each(['المجرّة', 'المجرة', 'مجره'])('Ctrl+K at / finds the galaxy of the session’s project in Arabic, typed as %s', async typed => {
  await open('ar')
  await until(() => placeholder() === 'صِف مهمة أو اطرح سؤالًا')
  const input = () => document.querySelector<HTMLInputElement>('[role="dialog"] input')
  const chosen = () => document.querySelector('[cmdk-item][data-selected="true"]')?.textContent
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ن', code: 'KeyK', ctrlKey: true })) })
  await until(() => input() !== null)
  typeInto(input()!, typed)
  await until(() => chosen() === 'المجرّة')
  act(() => { input()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })) })
  await until(() => window.location.pathname === '/projects/p1/galaxy')
})
