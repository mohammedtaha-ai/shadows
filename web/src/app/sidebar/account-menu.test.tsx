// @vitest-environment happy-dom
//
// The menu at the sidebar's foot: every row leads somewhere real, it claims no
// account of anyone's, and it closes as it opened.

import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { claudeHarness } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, choose, menuItem, startApp, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  localStorage.clear()
})

const menu = () => document.querySelector('[data-slot="dropdown-menu-content"]')
const rows = () => [...document.querySelectorAll('[role^="menuitem"]')].map(row => row.textContent)
const title = () => document.querySelector('[data-slot="dialog-title"]')?.textContent

async function openMenu(app: TestApp) {
  await until(() => app.button('Account menu') !== undefined)
  act(() => app.button('Account menu')!.click())
  await until(() => menu() !== null)
}

it('opens, lists only what this app has, and closes on Escape with the focus back', async () => {
  const app = open = await startApp('/projects/p1/new', answers())
  await openMenu(app)
  expect(rows()).toEqual([
    'SettingsCtrl+,', 'Your profile', 'Usage', 'Language', 'Keyboard shortcuts?', 'AYLUL agents',
    'External agents', 'Get plugins and skills', 'Code languages', 'Providers and API keys',
    'Switch to AYLUL',
  ])
  expect(document.querySelectorAll('[role^="menuitem"][aria-disabled="true"]')).toHaveLength(0)
  act(() => { document.activeElement!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })) })
  await until(() => menu() === null)
  await until(() => document.activeElement === app.button('Account menu'))
})

it.each([
  ['Your profile', 'Account'],
  ['Usage', 'Usage'],
  ['AYLUL agents', 'AYLUL agents'],
  ['External agents', 'External agents'],
  ['Code languages', 'Index & language servers'],
  ['Providers and API keys', 'Providers'],
])('%s opens its section over the page', async (row, section) => {
  const app = open = await startApp('/projects/p1/new', answers())
  await until(() => app.button('Account menu') !== undefined)
  await choose(app, 'Account menu', row)
  await until(() => title() === section)
  expect(app.path()).toBe('/projects/p1/new')
})

it('leads to the extensions page and to the other workspace', async () => {
  const app = open = await startApp('/projects/p1/new', answers())
  await until(() => app.button('Account menu') !== undefined)
  await choose(app, 'Account menu', 'Get plugins and skills')
  await until(() => app.path() === '/extensions')
  await until(() => menu() === null)
  await choose(app, 'Account menu', 'Switch to AYLUL')
  await until(() => app.path() === '/aylul')
})

it('shows the saved name, and how full the fullest reported limit is', async () => {
  const soon = Math.floor(Date.now() / 1000) + 3 * 86_400
  const app = open = await startApp('/projects/p1/new', answers({
    person: { name: 'Sample', aylul_calls_me: null, language: null, theme: 'system', updated_at: null },
    harnesses: [{ ...claudeHarness, limits: { observed_at: '2026-12-24T00:00:00Z', five_hour: null,
      seven_day: { utilization: 0.42, resets_at: soon } } as NonNullable<typeof claudeHarness.limits> }],
  }))
  await until(() => app.button('Account menu')?.textContent?.includes('Sample') === true)
  const trigger = app.button('Account menu')!
  const labels = trigger.getAttribute('aria-labelledby')!.split(' ')
  expect(labels).toHaveLength(2)
  expect(document.getElementById(labels[0]!)?.textContent).toBe('Sample')
  expect(labels[1]).toBe(trigger.id)
  await openMenu(app)
  await until(() => menuItem('Usage')?.textContent?.includes('42%') === true)
})
