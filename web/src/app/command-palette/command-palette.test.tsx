// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { projectFixture, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { startApp, typeInto, until, type TestApp } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; localStorage.clear() })

it('Ctrl+K finds a conversation of another project by part of its Arabic title, and Enter opens it', async () => {
  const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
  app = await startApp('/projects/p1/workspace', { ...answers(), 'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/threads': [{ ...threadFixture, id: 't2', project_id: 'p2', title: 'نظام بلاغات البلدية' }], 'GET /api/projects/p2/workflows': [] })
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', code: 'KeyK', ctrlKey: true })) })
  const input = () => document.querySelector<HTMLInputElement>('[role="dialog"] input')
  await until(() => input() !== null)
  typeInto(input()!, 'بلاغ')
  await until(() => document.querySelector('[cmdk-item][data-selected="true"]')?.textContent?.includes('نظام بلاغات') === true)
  act(() => { input()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })) })
  await until(() => app!.path() === '/projects/p2/threads/t2')
  expect(document.querySelector('[role="dialog"] input')).toBeNull()
})

const press = () => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', code: 'KeyK', ctrlKey: true })) })
const input = () => document.querySelector<HTMLInputElement>('[role="dialog"] input')
const found = () => [...document.querySelectorAll('[cmdk-item]')].map(item => item.textContent)
const chosen = () => document.querySelector('[cmdk-item][data-selected="true"]')?.textContent
const enter = () => act(() => { input()!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })) })

it('at / it offers the places of the project the new session is for, and no project’s on a page about none', async () => {
  const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
  localStorage.setItem('shadows.last-project', 'p2')
  app = await startApp('/', { ...answers(), 'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/threads': [], 'GET /api/projects/p2/workflows': [] })
  await until(() => app!.button('Project: Second') !== undefined)
  press()
  await until(() => input() !== null)
  typeInto(input()!, 'galaxy')
  await until(() => found().length === 1 && chosen() === 'Galaxy')
  enter()
  await until(() => app!.path() === '/projects/p2/galaxy')
  app.unmount()

  app = await startApp('/projects', { ...answers(), 'GET /api/projects': [projectFixture, second],
    'GET /api/projects/p2/threads': [], 'GET /api/projects/p2/workflows': [] })
  press()
  await until(() => input() !== null)
  typeInto(input()!, 'galaxy')
  await until(() => found().length === 0)
})
