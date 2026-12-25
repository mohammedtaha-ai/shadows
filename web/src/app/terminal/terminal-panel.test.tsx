// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { TerminalView } from '@/api/terminals'
import { answers } from '@/test/fake-daemon'
import { type Answer, startApp, type TestApp, until } from '@/test/test-app'

// The screen draws on a canvas over a live socket, which a test page has neither of.
vi.mock('./screen', () => ({ TerminalScreen: ({ label }: { label: string }) => <div data-screen={label} /> }))

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; localStorage.clear() })

const terminal = (number: number): TerminalView => ({ id: `term${number}`, number, opened_at: '2026-12-25T08:00:00Z' })
const drawn = () => document.querySelector('[data-screen]')?.getAttribute('data-screen')
const dialog = () => document.querySelector<HTMLElement>('[role="dialog"]')
const press = (name: string) => act(() => app!.button(name)!.click())
const inDialog = (name: string) => act(() =>
  [...dialog()!.querySelectorAll('button')].find(button => button.textContent === name)!.click())

async function open(table: Record<string, Answer>) {
  app = await startApp('/projects/p1/workspace', { ...answers(), ...table })
  await until(() => app!.button('Side panel') !== undefined)
  press('Side panel')
  await until(() => app!.button('Terminal') !== undefined)
  press('Terminal')
  await until(() => drawn() != null)
  return app
}

describe('closing a terminal', () => {
  it('asks first, and cancelling leaves it running', async () => {
    let list = [terminal(1), terminal(2)]
    const view = await open({
      'GET /api/projects/p1/terminals': () => Response.json(list),
      'DELETE /api/projects/p1/terminals/term2': () => { list = [terminal(1)]; return new Response(null, { status: 204 }) },
    })
    press('Close Terminal 2')
    await until(() => dialog() !== null)
    expect(dialog()!.textContent).toContain('Close Terminal 2?')
    expect(dialog()!.textContent).toContain('Anything still running in it ends')
    inDialog('Cancel')
    await until(() => dialog() === null)
    expect(view.calls.filter(call => call.startsWith('DELETE'))).toEqual([])
    expect(drawn()).toBe('Terminal 2')

    press('Close Terminal 2')
    await until(() => dialog() !== null)
    inDialog('Close the terminal')
    await until(() => dialog() === null && drawn() === 'Terminal 1')
    expect(view.calls.filter(call => call.startsWith('DELETE'))).toEqual(['DELETE /api/projects/p1/terminals/term2'])
  })

  it('says why it could not be closed, and stays', async () => {
    await open({
      'GET /api/projects/p1/terminals': [terminal(1)],
      'DELETE /api/projects/p1/terminals/term1': () => Response.json({ code: 'INTERNAL', message: 'the shell did not stop' }, { status: 500 }),
    })
    press('Close Terminal 1')
    await until(() => dialog() !== null)
    inDialog('Close the terminal')
    await until(() => dialog()?.textContent?.includes('the shell did not stop') === true)
    expect(drawn()).toBe('Terminal 1')
  })

  it('leaves the open terminal on screen when the list cannot be read again', async () => {
    let down = false
    const view = await open({
      'GET /api/projects/p1/terminals': () => down
        ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'database is locked' }, { status: 500 })
        : Response.json([terminal(1)]),
    })
    down = true
    await act(async () => { await view.queryClient.refetchQueries({ queryKey: ['project-terminals', 'p1'] }) })
    await until(() => view.text().includes('database is locked'))
    expect(drawn()).toBe('Terminal 1')
  })
})
