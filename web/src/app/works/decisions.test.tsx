// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { dialogButton, startApp, type TestApp, typeInto, until } from '@/test/test-app'
import { readWords, workPlace, writeWords } from '../kept-words'
import { combinedFixture, preparedFixture, refused, workAnswers, workChangesFixture, workFixture } from '@/test/work-fixtures'

let app: TestApp | undefined
beforeEach(() => { window.localStorage.clear() })
afterEach(() => { app?.unmount(); app = undefined })

const dialog = () => document.querySelector('[role="dialog"]')
const press = (name: string) => act(() => { (dialog() === null ? app!.button(name) : dialogButton(name))!.click() })
const sent = (path: string) => app!.calls.filter(call => call === path).length
const commands = () => app!.bodies.map(body => (body as { command_id?: string }).command_id).filter(id => id !== undefined)

async function open(answers = workAnswers()) {
  app = await startApp('/projects/p1/works/k1', answers)
  await until(() => document.querySelector('section[aria-label="What you can do with it"] button') !== null)
}

const second = workFixture({ id: 'k2', number: 2, owner: { kind: 'task', workflow_id: 'w1', version: 1, task: 2 } })
const withSecond = { 'GET /api/projects/p1/works': [workFixture(), second], 'GET /api/works/k2': second }

it('shows what comes in with a work before it moves, and moves it once however often it is pressed', async () => {
  let answer: (response: Response) => void = () => {}
  await open({
    ...workAnswers(), ...withSecond,
    'POST /api/projects/p1/works/prepare': { kind: 'ready', prepared: preparedFixture({ takes: ['k2', 'k1'], tree: 'tree-2' }) },
    'POST /api/works/accept': () => new Promise<Response>(resolve => { answer = resolve }),
  })
  press('Accept')
  await until(() => dialog()?.textContent.includes('It is built on these') === true)
  expect(dialog()!.textContent).toContain('orders.ts')
  expect(dialog()!.textContent).toContain('the checks run again first')
  expect(dialog()!.textContent).toContain('the branch main')
  expect(dialog()!.textContent).not.toContain('refs/')
  expect(sent('POST /api/works/accept')).toBe(0)
  const last = dialogButton('Accept')!
  act(() => { last.click(); last.click() })
  await until(() => sent('POST /api/works/accept') === 1)
  act(() => last.click())
  await act(async () => answer(Response.json({ kind: 'applied', commit: 'cccccccccccc', works: ['k2', 'k1'] })))
  await until(() => dialog() === null)
  expect(sent('POST /api/works/accept')).toBe(1)
  // Core has used it up: there is nothing left to let go of.
  expect(sent('DELETE /api/works/prepared/r1')).toBe(0)
})

it('lets go of what was put together when the dialog is closed', async () => {
  await open()
  press('Accept')
  await until(() => dialogButton('Accept') !== undefined)
  press('Cancel')
  await until(() => sent('DELETE /api/works/prepared/r1') === 1)
  expect(sent('POST /api/works/accept')).toBe(0)
})

it('offers the same command again after an answer that never came', async () => {
  let down = true
  await open({ ...workAnswers(), 'POST /api/works/accept': () => {
    if (down) throw new TypeError('Failed to fetch')
    return Response.json({ kind: 'applied', commit: 'cccccccccccc', works: ['k1'] })
  } })
  press('Accept')
  await until(() => dialogButton('Accept') !== undefined)
  press('Accept')
  await until(() => dialog()!.querySelector('[role="alert"]') !== null)
  press('Cancel')
  await until(() => dialog() === null)
  expect(sent('DELETE /api/works/prepared/r1')).toBe(0)
  down = false
  press('Accept')
  await until(() => dialogButton('Accept') !== undefined)
  press('Accept')
  await until(() => sent('POST /api/works/accept') === 2)
  expect(new Set(commands()).size).toBe(1)
  expect(sent('POST /api/projects/p1/works/prepare')).toBe(1)
})

it('puts it together again when the files moved meanwhile, and asks for the press again', async () => {
  let made = 0
  await open({
    ...workAnswers(), 'POST /api/works/accept': refused('prepare_again'),
    'POST /api/projects/p1/works/prepare': () => Response.json({ kind: 'ready', prepared: preparedFixture({ id: `r${++made}` }) }),
  })
  press('Accept')
  await until(() => dialogButton('Accept') !== undefined)
  press('Accept')
  await until(() => made === 2 && dialogButton('Accept') !== undefined)
  expect(dialog()!.textContent).toContain('Your files moved while this was open')
  expect(sent('POST /api/works/accept')).toBe(1)
})

it('names the files of a clash and takes them to the agent as words the person can still change', async () => {
  await open({
    ...workAnswers(), 'POST /api/projects/p1/works/prepare': { kind: 'conflict', work: 'k1', files: ['shop/orders.ts'] },
  })
  press('Accept')
  await until(() => dialog()?.textContent.includes('the same lines changed') === true)
  expect(dialog()!.textContent).toContain('orders.ts')
  expect(dialogButton('Accept')).toBeUndefined()
  press('Send back with these files')
  await until(() => document.querySelector('textarea') !== null)
  expect(document.querySelector('textarea')!.value).toContain('in: orders.ts')
  expect(sent('POST /api/works/k1/send-back')).toBe(0)
})

it.each([
  ['the person’s own edits', { kind: 'your_edits', files: ['shop/cart.ts'] }, 'cart.ts'],
  ['an open program', { kind: 'files_in_use', files: ['shop/data.db'] }, 'data.db'],
  ['a failed check', { kind: 'checks_not_passed', checks: ['T1/c2'], not_run: [], proved_nothing: [] }, 'c2'],
])('names what keeps a work out: %s', async (_, reason, name) => {
  await open({ ...workAnswers(), 'POST /api/works/accept': { kind: 'held', reason } })
  press('Accept')
  await until(() => dialogButton('Accept') !== undefined)
  press('Accept')
  await until(() => dialog()?.querySelector('[role="alert"]') != null)
  expect(dialog()!.textContent).toContain(name)
})

it('lets a result in over checks that did not pass only with the person’s reason, and names the run it is over', async () => {
  await open({
    ...workAnswers({ work: workFixture({ reason: { kind: 'checks_not_passed', checks: ['c2'], not_run: [], proved_nothing: [] } }) }),
    'GET /api/works/k1/combined-checks': combinedFixture(),
    'POST /api/works/accept': { kind: 'applied', commit: 'cccccccccccc', works: ['k1'] },
  })
  const over = 'Accept although they did not pass'
  press('Accept')
  await until(() => dialogButton(over) !== undefined)
  expect(dialog()!.textContent).toContain('c2')
  expect(dialog()!.textContent).toContain('orders.ts')
  expect(dialogButton(over)!.disabled).toBe(true)
  typeInto(dialog()!.querySelector('input')!, '  The shop opens tonight ')
  await until(() => !dialogButton(over)!.disabled)
  press(over)
  await until(() => dialog() === null)
  expect(app!.bodies.at(-1)).toMatchObject({ prepared: 'r0', despite: { run: 'run1', commit: 'dddddddddddd', reason: 'The shop opens tonight' } })
  // What was put together only to be shown goes.
  await until(() => sent('DELETE /api/works/prepared/r1') === 1)
})

it('asks for the checks again, and for no reason, once the files are others than the ones they ran on', async () => {
  await open({
    ...workAnswers({ work: workFixture({ reason: { kind: 'checks_not_passed', checks: ['c2'], not_run: [], proved_nothing: [] } }) }),
    'GET /api/works/k1/combined-checks': combinedFixture({ tree: 'tree-0' }),
    'POST /api/works/accept': { kind: 'checking' },
  })
  press('Accept')
  await until(() => dialogButton('Accept') !== undefined)
  expect(dialog()!.querySelector('input')).toBeNull()
  press('Accept')
  await until(() => sent('POST /api/works/accept') === 1)
  expect(app!.bodies.at(-1)).toMatchObject({ prepared: 'r1', despite: null })
})

it('keeps the reason that was typed when letting it in failed', async () => {
  await open({
    ...workAnswers({ work: workFixture({ reason: { kind: 'checks_not_passed', checks: ['c2'], not_run: [], proved_nothing: [] } }) }),
    'GET /api/works/k1/combined-checks': combinedFixture(),
    'POST /api/works/accept': { kind: 'held', reason: { kind: 'your_edits', files: ['shop/cart.ts'] } },
  })
  press('Accept')
  await until(() => dialog()?.querySelector('input') != null)
  typeInto(dialog()!.querySelector('input')!, 'The shop opens tonight')
  await until(() => !dialogButton('Accept although they did not pass')!.disabled)
  press('Accept although they did not pass')
  await until(() => dialog()?.textContent.includes('cart.ts') === true)
  press('Try again')
  await until(() => dialog()?.querySelector('input') != null)
  expect(dialog()!.querySelector('input')!.value).toBe('The shop opens tonight')
})

it.each(['undone', 'rejected'] as const)('says how the task goes on where Core takes no words for its agent: %s', async state => {
  await open(workAnswers({ work: workFixture({ state }) }))
  const actions = document.querySelector('section[aria-label="What you can do with it"]')!
  expect([...actions.querySelectorAll('button')].map(button => button.textContent)).toEqual(['Delete its copy'])
  expect(actions.textContent).toContain('start its task again')
})

it('still shows the words for its agent when the work came in before they were sent', async () => {
  writeWords(workPlace('k1'), { text: 'Round the total up' })
  await open(workAnswers({ work: workFixture({ state: 'applied', applied_commit: 'cccccccccccc' }) }))
  expect(app!.text()).toContain('Round the total up')
  press('Remove these words')
  await until(() => !app!.text().includes('Round the total up'))
  expect(readWords(workPlace('k1'))?.text ?? '').toBe('')
})

it('says that a running agent is stopped before its work is rejected', async () => {
  await open(workAnswers({ work: workFixture({ state: 'open', result: null, result_tree: null }) }))
  press('Reject')
  await until(() => dialog() !== null)
  expect(dialog()!.textContent).toContain('is stopped first')
})

it('offers no way back to the agent for a conversation’s own work: its conversation is that way', async () => {
  await open(workAnswers({ work: workFixture({ owner: { kind: 'thread', thread_id: 't1' } }) }))
  expect(app!.button('Accept')).toBeDefined()
  expect(app!.button('Send back')).toBeUndefined()
})

it('keeps the words of a send back that failed, through a reload, and sends them as the same command', async () => {
  let down = true
  const answers = { ...workAnswers(), 'POST /api/works/k1/send-back': () => {
    if (down) throw new TypeError('Failed to fetch')
    return Response.json(workFixture({ state: 'open', result: null }))
  } }
  const form = () => document.querySelector('textarea')?.parentElement
  const send = () => act(() => { [...form()!.querySelectorAll('button')].find(b => b.textContent === 'Send back')!.click() })
  await open(answers)
  press('Send back')
  await until(() => form() !== undefined)
  typeInto(document.querySelector('textarea')!, 'The total is wrong')
  send()
  await until(() => sent('POST /api/works/k1/send-back') === 1 && form()!.querySelector('[role="alert"]') !== null)
  const first = commands()
  app!.unmount()
  down = false
  await open(answers)
  await until(() => form() !== undefined)
  expect(document.querySelector('textarea')!.value).toBe('The total is wrong')
  send()
  await until(() => document.querySelector('textarea') === null)
  expect(commands()).toEqual(first)
})

it('rejects a work only after saying which others go with it, and that nothing is deleted', async () => {
  await open({
    ...workAnswers(), ...withSecond,
    'POST /api/works/k1/reject': async (request: Request) => {
      const { include_dependents: all } = await request.json() as { include_dependents: boolean }
      return all ? Response.json({ works: ['k1', 'k2'] }) : refused('stood_on', { works: ['k2'] })()
    },
  })
  press('Reject')
  await until(() => dialog() !== null)
  expect(dialog()!.textContent).toContain('Nothing is deleted')
  press('Reject')
  await until(() => dialogButton('Reject all of them') !== undefined)
  press('Reject all of them')
  await until(() => dialog() === null)
  const asked = app!.bodies.map(body => (body as { include_dependents?: boolean }).include_dependents).filter(all => all !== undefined)
  expect(asked).toEqual([false, true])
})

  it('refuses to accept a loss without a current preview token', async () => {
    await open(workAnswers({
      work: workFixture({ state: 'rejected' }),
      changes: workChangesFixture({ not_kept: ['shop/data.db'] }),
    }))
    press('Delete its copy')
    await until(() => dialog()?.textContent.includes('data.db') === true)
    expect(app!.checkbox('I know these files are lost for good')!.disabled).toBe(true)
    expect(dialogButton('Delete its copy')!.disabled).toBe(true)
    expect(sent('DELETE /api/works/k1')).toBe(0)
  })

it('names what deleting loses for good, and does not delete before the person agrees to it', async () => {
  await open({
    ...workAnswers({ work: workFixture({ state: 'rejected' }), changes: workChangesFixture({ not_kept: ['shop/data.db'], loss_review: 'preview-1' }) }),
    'DELETE /api/works/k1': { files: 1, commits: 0, kept_ref: 'refs/shadows/kept/1' },
  })
  press('Delete its copy')
  await until(() => dialog()?.textContent.includes('data.db') === true)
  expect(dialogButton('Delete its copy')!.disabled).toBe(true)
  act(() => app!.checkbox('I know these files are lost for good')!.click())
  await until(() => !dialogButton('Delete its copy')!.disabled)
  press('Delete its copy')
  await until(() => sent('DELETE /api/works/k1') === 1)
  expect(app!.urls.find(url => url.startsWith('DELETE /api/works/k1'))).toContain('accept_not_kept=true')
  expect(app!.urls.find(url => url.startsWith('DELETE /api/works/k1'))).toContain('loss_review=preview-1')
  await until(() => app!.text().includes('refs/shadows/kept/1'))
})

it('says why an accepted work cannot be taken back out, naming what is built on it', async () => {
  await open({
    ...workAnswers({ work: workFixture({ state: 'applied', applied_commit: 'cccccccccccc' }) }), ...withSecond,
    'POST /api/works/k1/undo': refused('stood_on', { works: ['k2'] }),
  })
  press('Take it back out')
  await until(() => dialog() !== null)
  press('Take it back out')
  await until(() => dialog()?.querySelector('[role="alert"]') != null)
  expect(dialog()!.textContent).toContain('Other works are built on this one.')
  expect(dialog()!.textContent).toContain('T2')
})

it('gives the focus back to what the person can do once a dialog closes', async () => {
  await open()
  const button = app!.button('Reject')!
  act(() => button.focus())
  press('Reject')
  await until(() => dialog() !== null)
  press('Cancel')
  await until(() => dialog() === null && document.activeElement !== document.body)
  expect(document.querySelector('section[aria-label="What you can do with it"]')!.contains(document.activeElement)).toBe(true)
})
