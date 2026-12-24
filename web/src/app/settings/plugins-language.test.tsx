// @vitest-environment happy-dom
// test-app resets the module registry once, so it loads before the code under test.
import { typeInto } from '@/test/test-app'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'
import type { McpItem } from '@/api/extensions'
import { savePersonAnswer, type Person } from '@/api/person'
import { I18nProvider } from '@/i18n'
import { ExtensionImport } from './extension-import'
import { ExtensionList } from './extension-list'
import { McpForm } from './mcp-form'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const person = (language: 'en' | 'ar'): Person => ({ name: 'Mohammed', aylul_calls_me: null, language, theme: 'system', updated_at: null })
let root: Root | undefined
afterEach(() => { act(() => root?.unmount()); document.body.replaceChildren(); vi.unstubAllGlobals() })
const field = (name: string) => document.querySelector<HTMLInputElement>(`[aria-label="${name}"]`)!
const text = () => document.body.textContent ?? ''

async function mount(language: 'en' | 'ar', node: React.ReactNode) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity } } })
  await savePersonAnswer(client, person(language))
  const container = document.createElement('div'); document.body.append(container); root = createRoot(container)
  await act(async () => { root!.render(<QueryClientProvider client={client}><I18nProvider>{node}</I18nProvider></QueryClientProvider>) })
  return client
}

const tool: McpItem = { id: 'm1', name: 'research', description: 'Research tools', transport: { type: 'stdio', command: 'npx', args: ['-y'], env: [{ name: 'API_TOKEN', set: true }] } }

it('shows the MCP form in Arabic with commands and names left-to-right and secrets hidden', async () => {
  await mount('ar', <McpForm item={tool} onDone={() => {}} />)
  expect(text()).toContain('حفظ أداة MCP')
  expect(field('أمر MCP').value).toBe('npx')
  expect(field('أمر MCP').dir).toBe('ltr')
  expect(field('المعامل 1').dir).toBe('ltr')
  expect(field('اسم السر 1').value).toBe('API_TOKEN')
  expect(field('اسم السر 1').dir).toBe('ltr')
  expect(field('قيمة السر 1').type).toBe('password')
  expect(text()).toContain('اسم متغير البيئة')
  expect(text()).not.toContain('Save MCP tool')
})

it('keeps unsaved MCP entries when the language switches', async () => {
  const client = await mount('en', <McpForm item={null} onDone={() => {}} />)
  typeInto(field('MCP name'), 'tools'); typeInto(field('MCP URL'), 'https://example.com/mcp')
  act(() => [...document.querySelectorAll<HTMLButtonElement>('button')].find(b => b.textContent === 'Add header')!.click())
  typeInto(field('Secret name 1'), 'Authorization'); typeInto(field('Secret value 1'), 'synthetic-secret')
  await act(async () => { await savePersonAnswer(client, person('ar')) })
  await act(async () => { await new Promise(r => setTimeout(r, 20)) })
  expect(text()).toContain('إضافة أداة MCP')
  expect(field('اسم أداة MCP').value).toBe('tools')
  expect(field('عنوان URL لأداة MCP').value).toBe('https://example.com/mcp')
  expect(field('عنوان URL لأداة MCP').dir).toBe('ltr')
  expect(field('اسم السر 1').value).toBe('Authorization')
  expect(field('قيمة السر 1').value).toBe('synthetic-secret')
  expect(text()).not.toContain('synthetic-secret')
})

it('shows the import form and the list in Arabic and in English', async () => {
  await mount('ar', <><ExtensionImport kind="plugin" onDone={() => {}} /><ExtensionList kind="plugin" items={[]} /></>)
  expect(field('مسار المجلد').dir).toBe('ltr')
  expect(field('رجوع')).not.toBeNull()
  expect(text()).toContain('لا توجد ملحقات بعد.')
  act(() => root!.unmount())
  document.body.replaceChildren()
  await mount('en', <><ExtensionImport kind="plugin" onDone={() => {}} /><ExtensionList kind="skill" items={[]} /></>)
  expect(field('Folder path')).not.toBeNull()
  expect(text()).toContain('No skills yet.')
})
