// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { type TestApp, openSettings, startApp, until } from '@/test/test-app'

const fixture = vi.hoisted(() => ({ desktop: false }))
vi.mock('@/desktop/runtime', () => ({ isDesktop: () => fixture.desktop }))

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  localStorage.clear()
  fixture.desktop = false
})

const general = () => document.querySelector('form[aria-label="General preferences"]')

describe('settings', () => {
  it("the sidebar's Settings opens the dialog on General", async () => {
    const app = (open = await startApp('/', answers()))
    await openSettings(app)
    await until(() => general() !== null)
    expect(document.querySelector('[role="dialog"]')).not.toBeNull()
    expect(document.querySelector('[data-slot="dialog-title"]')?.textContent).toBe('Appearance & language')
    expect(app.path()).toBe('/')
    expect(window.location.search).toContain('settings=general')
  })

  it('the dialog lists its sections in groups', async () => {
    const app = (open = await startApp('/', answers()))
    fixture.desktop = true
    await openSettings(app)
    await until(() => document.querySelector('[role="dialog"]') !== null)
    const nav = document.querySelector('nav[aria-label="Settings sections"]')
    expect([...nav!.querySelectorAll('h2, button')].map(element => element.textContent).join(' ')).toBe('General Appearance & language Account Notifications Agents & models Providers Voice Claude Code & Codex AYLUL agents External agents Lasting permissions Code Index & language servers Desktop Window & startup AYLUL character Local Core More Usage Advanced')
  })

  it('Escape closes the dialog and keeps the page', async () => {
    const app = (open = await startApp('/projects/p1', answers()))
    await until(() => app.path() === '/projects/p1')
    const path = app.path()
    const trigger = await openSettings(app)
    await until(() => general() !== null)
    act(() => document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))
    await until(() => document.querySelector('[role="dialog"]') === null)
    expect(app.path()).toBe(path)
    expect(window.location.search).not.toContain('settings')
    await until(() => document.activeElement === trigger)
  })

  it('a backdrop click closes the dialog and keeps the page', async () => {
    const app = (open = await startApp('/', answers()))
    const trigger = await openSettings(app)
    await until(() => general() !== null)
    const backdrop = document.querySelector<HTMLElement>('[data-slot="dialog-overlay"]')!
    act(() => {
      backdrop.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0 }))
      backdrop.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, button: 0 }))
      backdrop.click()
    })
    await until(() => document.querySelector('[role="dialog"]') === null)
    expect(app.path()).toBe('/')
    expect(window.location.search).not.toContain('settings')
    await until(() => document.activeElement === trigger)
  })

  it('Ctrl+, opens General with the sidebar hidden, and leaves an open section alone', async () => {
    const app = (open = await startApp('/projects/p1/new', answers()))
    await until(() => app.button('Hide sidebar') !== undefined)
    act(() => app.button('Hide sidebar')!.click())
    await until(() => document.querySelector('#app-sidebar') === null)
    const press = () => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { code: 'Comma', key: ',', ctrlKey: true, bubbles: true })) })
    press()
    await until(() => general() !== null)
    expect(app.path()).toBe('/projects/p1/new')
    act(() => app.button('Usage')!.click())
    await until(() => document.querySelector('[data-slot="dialog-title"]')?.textContent === 'Usage')
    press()
    expect(document.querySelector('[data-slot="dialog-title"]')?.textContent).toBe('Usage')
    act(() => app.button('Close')!.click())
    await until(() => document.querySelector('[role="dialog"]') === null)
  })

  it('/settings redirects to the dialog', async () => {
    const app = (open = await startApp('/settings', answers()))
    await until(() => general() !== null)
    expect(app.path()).toBe('/')
    expect(document.querySelector('[data-slot="dialog-title"]')?.textContent).toBe('Appearance & language')
  })

  it('a desktop-only section in the browser falls back to General', async () => {
    open = await startApp('/?settings=character', answers())
    await until(() => general() !== null)
    expect(document.querySelector('[data-slot="dialog-title"]')?.textContent).toBe('Appearance & language')
    expect(document.querySelector('nav[aria-label="Settings sections"]')?.textContent).not.toContain('Desktop')
    expect(document.querySelector('nav[aria-label="Settings sections"]')?.textContent).toContain('Account')
  })

  it('the window and startup section stays out of the browser', async () => {
    open = await startApp('/?settings=window', answers())
    await until(() => general() !== null)
    expect(document.querySelector('[data-slot="dialog-title"]')?.textContent).toBe('Appearance & language')
    expect(open.button('Window & startup')).toBeUndefined()
    expect(document.querySelector('section[aria-label="Desktop preferences"]')).toBeNull()
  })

  it('an unknown or hidden section falls back to General', async () => {
    open = await startApp('/?settings=unknown-section', answers())
    await until(() => general() !== null)
    expect(document.querySelector('[data-slot="dialog-title"]')?.textContent).toBe('Appearance & language')
  })

  it('opening_code_shows_its_servers', async () => {
    open = await startApp('/projects/p1/new?settings=code', { ...answers(), 'GET /api/projects/p1/code/servers': [
      { id: 'gopls', added: false, wanted: true, extensions: ['.go'], state: { state: 'running' }, install: null },
    ] })
    await until(() => open!.button('Language servers') !== undefined)
    act(() => open!.button('Language servers')!.click())
    expect(document.querySelector('ul[aria-label="Language servers"]')?.textContent).toContain('Go')
    expect(document.querySelector('[data-slot="dialog-title"]')?.textContent).toBe('Index & language servers')
  })
})
