// @vitest-environment happy-dom
//
// Session-setting changes over a faked daemon preserve Core's answers.

import { sessionKeys } from '@/api/sessions'
import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { choice, fakeChoices, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { loadTestRouter } from '@/test/load-router'
import { type TestApp, choose, menuItem, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => {
  open?.unmount()
  open = null
  vi.restoreAllMocks()
})

async function start(url: string, table: ReturnType<typeof answers>): Promise<TestApp> {
  open = await startApp(url, {
    'PUT /api/threads/t1/session/mode': async (r: Request) => {
      const { mode } = await r.json() as { mode: string }
      return Response.json({ ...fakeChoices, current: { ...fakeChoices.current, mode } })
    },
    ...table,
  })
  return open
}

/** The session answered and the thread's turns are known: Send can act. */
const ready = (app: TestApp) => () =>
  app.button('fake-large') !== undefined && app.calls.includes('GET /api/threads/t1/operations')

const textarea = (app: TestApp) => {
  const box = app.container.querySelector('textarea')
  if (box === null) throw new Error('no message box')
  return box
}

const turnStarts = (app: TestApp) =>
  app.calls.filter((c) => c === 'POST /api/threads/t1/turns').length

describe('session settings', () => {
  it('reads current choices before reapplying a model after timeout',async()=>{
    let reads=0
    const app=await start('/projects/p1/threads/t1',answers({
      session:()=>Response.json(++reads===1?fakeChoices:{...fakeChoices,current:{...fakeChoices.current,model:'fake-small'}}),
      model:()=>Response.json({code:'REQUEST_TIMEOUT',message:'timeout'},{status:504}),
    }))
    await until(ready(app))
    await choose(app,'fake-large','fake-small')
    await until(()=>reads===2 && !!app.button('fake-small'))
    expect(app.calls.filter(c=>c==='PUT /api/threads/t1/session/model')).toHaveLength(1)
  })
  it('choosing Auto saves at once and shows only Core’s answer', async () => {
    let release!: () => void
    const app = await start('/projects/p1/threads/t1', {
      ...answers(),
      'PUT /api/threads/t1/session/mode': () => new Promise<Response>(resolve => {
        release = () => resolve(Response.json(fakeChoices))
      }),
    })
    await until(ready(app))
    await choose(app, 'Mode', 'Auto')
    await until(() => app.bodies.length === 1)
    expect(app.bodies).toEqual([{ command_id: expect.any(String), mode: 'auto' }])
    expect(app.button('Mode')?.textContent).toContain('Accept edits')
    expect(app.button('Mode')?.disabled).toBe(true)
    expect(app.button('Send')?.disabled).toBe(true)
    expect(turnStarts(app)).toBe(0)
    act(() => release())
    await until(() => app.button('Mode')?.disabled === false)
    expect(app.button('Mode')?.textContent).toContain('Accept edits')
    expect(app.button('Auto')).toBeUndefined()
  })

  it('Auto survives navigating away and back and a fresh QueryClient remount', async () => {
    let core = fakeChoices
    const routes = {
      ...answers({ session: () => Response.json(core) }),
      'PUT /api/threads/t1/session/mode': async (r: Request) => {
        const { mode } = await r.json() as { mode: string }
        core = { ...core, current: { ...core.current, mode } }
        return Response.json(core)
      },
    }
    const app = await start('/projects/p1/threads/t1', routes)
    await until(ready(app))
    await choose(app, 'Mode', 'Auto')
    await until(() => app.button('Auto')?.disabled === false)
    const { router } = await import('@/router')
    await act(() => router.navigate({ to: '/projects/$projectId/settings', params: { projectId: 'p1' } }))
    // Project settings has its own instructions textarea.
    await until(() => app.path() === '/projects/p1/settings' &&
      app.container.querySelector('textarea[aria-label="Message"]') === null)
    await act(() => router.navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId: 'p1', threadId: 't1' } }))
    await until(() => app.button('Auto') !== undefined)
    const previousClient = app.queryClient
    app.unmount()
    open = null
    const remounted = await start('/projects/p1/threads/t1', routes)
    await until(() => remounted.button('Auto') !== undefined)
    expect(remounted.queryClient).not.toBe(previousClient)
    expect(remounted.calls).toContain('POST /api/threads/t1/session')
    expect(remounted.calls).not.toContain('PUT /api/threads/t1/session/mode')
  })

  it.each([
    [403, 'MODE_NOT_ALLOWED', 'This project does not allow Auto'],
    [409, 'COMMAND_CONFLICT', 'This command was already used with another mode'],
    [422, 'SETTING_NOT_OFFERED', 'The harness has no such mode'],
  ])('a mode refusal %s keeps Core’s mode and shows its message', async (status, code, message) => {
    const app = await start('/projects/p1/threads/t1', {
      ...answers(),
      'PUT /api/threads/t1/session/mode': () => Response.json({ code, message }, { status }),
    })
    await until(ready(app))
    typeInto(textarea(app), 'Keep this prompt')
    await choose(app, 'Mode', 'Auto')
    await until(() => app.text().includes(message))
    expect(app.button('Mode')?.textContent).toContain('Accept edits')
    expect(textarea(app).value).toBe('Keep this prompt')
    await choose(app, 'Mode', 'Auto')
    await until(() => app.bodies.length === 2 && app.button('Mode')?.disabled === false)
    const [first, second] = app.bodies as { command_id: string }[]
    expect(second.command_id).not.toBe(first.command_id)
    expect(turnStarts(app)).toBe(0)
  })

  it('a lost mode answer keeps Core’s mode and retries with the same command id', async () => {
    let attempts = 0
    const app = await start('/projects/p1/threads/t1', {
      ...answers(),
      'PUT /api/threads/t1/session/mode': () => {
        if (++attempts === 1) throw new TypeError('connection lost')
        return Response.json({ ...fakeChoices, current: { ...fakeChoices.current, mode: 'auto' } })
      },
    })
    await until(ready(app))
    await choose(app, 'Mode', 'Auto')
    await until(() => app.text().includes('The daemon is not reachable.'))
    expect(app.button('Mode')?.textContent).toContain('Accept edits')
    expect(app.calls.filter(c => c === 'PUT /api/threads/t1/session/mode')).toHaveLength(1)
    await choose(app, 'Mode', 'Auto')
    await until(() => app.button('Auto')?.disabled === false)
    expect(app.bodies).toHaveLength(2)
    expect(app.bodies[1]).toEqual(app.bodies[0])
    expect(app.text()).not.toContain('The daemon is not reachable.')
  })

  it('a mode save cancels an older session read before caching Core’s answer', async () => {
    let release!: () => void
    let reads = 0
    const app = await start('/projects/p1/threads/t1', {
      ...answers({ session: () => ++reads === 1 ? Response.json(fakeChoices) : new Promise<Response>(resolve => {
        release = () => resolve(Response.json(fakeChoices))
      }) }),
    })
    await until(ready(app))
    const key = sessionKeys.choices('t1')
    let refetch!: Promise<void>
    act(() => { refetch = app.queryClient.refetchQueries({ queryKey: key, exact: true }) })
    await until(() => reads === 2)
    await choose(app, 'Mode', 'Auto')
    await until(() => app.button('Auto')?.disabled === false)
    await act(async () => { release(); await refetch })
    expect(app.queryClient.getQueryData(key)).toEqual({ ...fakeChoices, current: { ...fakeChoices.current, mode: 'auto' } })
    expect(app.button('Mode')?.textContent).toContain('Auto')
  })

  it('switching conversations isolates their modes and a late save answer', async () => {
    let release!: () => void
    const second = { ...threadFixture, id: 't2', title: 'Second conversation' }
    const app = await start('/projects/p1/threads/t1', {
      ...answers(),
      'GET /api/projects/p1/threads': [threadFixture, second],
      'POST /api/threads/t2/session': fakeChoices,
      'GET /api/threads/t2/entries': [],
      'GET /api/threads/t2/operations': [],
      'GET /api/threads/t2/queue': [],
      'PUT /api/threads/t1/session/mode': () => new Promise<Response>(resolve => {
        release = () => resolve(Response.json({ ...fakeChoices, current: { ...fakeChoices.current, mode: 'auto' } }))
      }),
    })
    await until(ready(app))
    await choose(app, 'Mode', 'Auto')
    await until(() => app.button('Mode')?.disabled === true)
    const { router } = await import('@/router')
    await act(() => router.navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId: 'p1', threadId: 't2' } }))
    await until(() => app.button('Mode')?.disabled === false)
    expect(app.button('Mode')?.textContent).toContain('Accept edits')
    act(() => release())
    await until(() => app.queryClient.getQueryData<{ current: { mode: string } }>(sessionKeys.choices('t1'))?.current.mode === 'auto')
    expect(app.button('Mode')?.textContent).toContain('Accept edits')
    await act(() => router.navigate({ to: '/projects/$projectId/threads/$threadId', params: { projectId: 'p1', threadId: 't1' } }))
    await until(() => app.button('Auto')?.disabled === false)
    expect(app.calls).not.toContain('PUT /api/threads/t2/session/mode')
  })

  it('every mode choice uses a fresh command and options frames remain authoritative', async () => {
    const app = await start('/projects/p1/threads/t1', answers())
    await until(ready(app))
    await choose(app, 'Mode', 'Auto')
    await until(() => app.button('Auto')?.disabled === false)
    act(() => app.pushFrame('options', { thread_id: 't1', choices: fakeChoices }))
    await until(() => app.button('Accept edits') !== undefined)
    await choose(app, 'Mode', 'Auto')
    await until(() => app.button('Auto')?.disabled === false)
    const [first, second] = app.bodies as { command_id: string }[]
    expect(second.command_id).not.toBe(first.command_id)
    expect(app.bodies).toHaveLength(2)
    expect(turnStarts(app)).toBe(0)
  })

  it('choosing a value closes its menu, so it never covers Send', async () => {
    const app = await start('/projects/p1/threads/t1', answers())
    await until(ready(app))
    await choose(app, 'Accept edits', 'Auto')
    await until(() => app.button('Auto')?.disabled === false)
    await until(() => menuItem('Auto') === undefined)
    expect(app.button('Auto')).toBeDefined()
  })

  it('a model without auto moves the mode and the bar says so', async () => {
    const app = await start('/projects/p1/threads/t1', answers())
    await until(ready(app))
    await choose(app, 'Accept edits', 'Auto')
    await until(() => app.button('Auto')?.disabled === false)
    // The daemon answers the model change with the session's choices, whose
    // current mode is acceptEdits.
    await choose(app, 'fake-large', 'fake-small')
    await until(() => app.text().includes('fake-small does not offer Auto; switched to Accept edits'))
    expect(app.button('Accept edits')).toBeDefined()
  })

  it('picking a model sets it on the session at once, so its efforts show before Send', async () => {
    let release!: () => void
    let held = fakeChoices
    const small = {
      ...fakeChoices,
      efforts: [choice('low'), choice('high')],
      current: { ...fakeChoices.current, model: 'fake-small' },
    }
    const app = await start(
      '/projects/p1/threads/t1',
      answers({
        model: () =>
          new Promise<Response>((r) => {
            release = () => {
              held = small
              r(Response.json(small))
            }
          }),
        // The session's model is kept, as the daemon keeps it.
        effort: async (r: Request) => {
          const { effort } = (await r.json()) as { effort: string }
          return Response.json({ ...held, current: { ...held.current, effort } })
        },
      }),
    )
    await until(ready(app))
    await choose(app, 'high', 'max')
    await until(() => app.button('max')?.disabled === false)
    await choose(app, 'fake-large', 'fake-small')
    await until(() => app.bodies.length === 2)
    expect(app.calls.at(-1)).toBe('PUT /api/threads/t1/session/model')
    expect(app.bodies).toEqual([{ effort: 'max' }, { model: 'fake-small' }])
    // While the session changes, the effort menu is off and Send waits.
    typeInto(textarea(app), 'hi')
    expect(app.button('max')?.disabled).toBe(true)
    expect(app.button('Send')?.disabled).toBe(true)
    act(() => release())
    // The effort is the one the session reports for fake-small, which offers
    // no max; it is not set back to the person's previous one.
    await until(() => app.button('high')?.disabled === false)
    act(() => app.button('high')?.click())
    await until(() => menuItem('low') !== undefined)
    expect(menuItem('max')).toBeUndefined()
    expect(app.button('Send')?.disabled).toBe(false)
    expect(app.bodies).toHaveLength(2)
    expect(turnStarts(app)).toBe(0)
  })

  it('a picked model ends at the effort its answer reports, not an earlier report', async () => {
    // A model change can report its carried effort before the daemon
    // answers with the remembered effort that must stand.
    let release!: () => void
    const small = (effort: string) => ({
      ...fakeChoices,
      efforts: [choice('low'), choice('high')],
      current: { ...fakeChoices.current, model: 'fake-small', effort },
    })
    const app = await start(
      '/projects/p1/threads/t1',
      answers({
        model: () =>
          new Promise<Response>((r) => {
            release = () => r(Response.json(small('high')))
          }),
      }),
    )
    await until(ready(app))
    await choose(app, 'fake-large', 'fake-small')
    await until(() => app.bodies.length === 1)
    act(() => app.pushFrame('options', { thread_id: 't1', choices: small('low') }))
    await until(() => app.button('low') !== undefined)
    act(() => release())
    await until(() => app.button('high')?.disabled === false)
    // The remembered effort stands: nothing sets the carried one back.
    expect(app.bodies).toEqual([{ model: 'fake-small' }])
  })

  describe('one choice of a model is one request', () => {
    const holding = (model: string) => ({ ...fakeChoices, current: { ...fakeChoices.current, model } })
    const PUT = 'PUT /api/threads/t1/session/model'
    const asked = (app: TestApp) => app.calls.filter(call => call === PUT).length
    const pause = (ms: number) => new Promise(resolve => setTimeout(resolve, ms))
    const settle = () => act(async () => { await pause(120) })

    /** Picks fake-small. Core holds a model from the moment it is asked, as it does, and its
     * answers wait for `release`, which lets the latest one go. `report` is a report alone;
     * `elsewhere` is another page's choice, which Core holds and then reports. */
    async function picked(readable = () => true) {
      const waiting: (() => void)[] = []
      let core = 'fake-large'
      const app = await start('/projects/p1/threads/t1', {
        ...answers({
          session: () => readable() ? Response.json(holding(core)) : Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Busy.' }, { status: 503 }),
          model: async (request: Request) => {
            core = (await request.json() as { model: string }).model
            const answer = holding(core)
            return new Promise<Response>(resolve => { waiting.push(() => resolve(Response.json(answer))) })
          },
        }),
        'GET /api/projects/p1/threads': [threadFixture, { ...threadFixture, id: 't2', title: 'Second conversation' }],
        'POST /api/threads/t2/session': fakeChoices,
        'GET /api/threads/t2/entries': [], 'GET /api/threads/t2/operations': [], 'GET /api/threads/t2/queue': [],
      })
      await until(ready(app))
      await choose(app, 'fake-large', 'fake-small')
      await until(() => waiting.length === 1)
      const report = (model: string) => act(() => app.pushFrame('options', { thread_id: 't1', choices: holding(model) }))
      return { app, waiting, release: () => waiting.at(-1)!(), report, elsewhere: (model: string) => { core = model; report(model) } }
    }

    it('when Core only answers', async () => {
      for (let round = 0; round < 3; round += 1) {
        const { app, release } = await picked()
        await act(async () => release())
        await settle()
        expect(asked(app)).toBe(1)
        expect(app.button('fake-small')?.disabled).toBe(false)
        app.unmount()
        open = null
      }
    })

    it('when a report from before it comes just before the answer', async () => {
      const { app, release, report } = await picked()
      report('fake-large')
      await act(() => pause(20))
      await act(async () => release())
      await settle()
      expect(asked(app)).toBe(1)
      expect(app.button('fake-small')?.disabled).toBe(false)
    })

    it.each([0, 10, 50])('when a report from before it comes %i ms after the answer, and the next choice is asked', async late => {
      const { app, waiting, release, report, elsewhere } = await picked()
      await act(async () => release())
      await act(() => pause(late))
      report('fake-large')
      await settle()
      expect(asked(app)).toBe(1)
      expect(app.button('fake-small')?.disabled).toBe(false)

      // A new choice is asked, though the change's own report has not come yet.
      await choose(app, 'fake-small', 'fake-large')
      await until(() => waiting.length === 2)
      await act(async () => release())
      await settle()
      expect(app.bodies).toEqual([{ model: 'fake-small' }, { model: 'fake-large' }])
      expect(app.button('fake-large')?.disabled).toBe(false)

      // The change's own report ends the wait for it: what comes after is news.
      report('fake-large')
      elsewhere('fake-small')
      await until(() => app.button('fake-small')?.disabled === false)
      expect(asked(app)).toBe(2)
    })

    it.each(['here', 'after leaving and coming back'])('and one whose own report was lost does not hide another page’s, %s', async where => {
      const { app, release, elsewhere } = await picked()
      await act(async () => release())
      await until(() => app.button('fake-small')?.disabled === false)
      if (where !== 'here') {
        const router = await loadTestRouter()
        for (const threadId of ['t2', 't1']) {
          await act(() => router.navigate({ href: `/projects/p1/threads/${threadId}` }))
          await until(() => app.path().endsWith(threadId) && app.button(threadId === 't2' ? 'fake-large' : 'fake-small')?.disabled === false)
        }
        await until(() => app.sources.filter(source => source.param('thread_id') === 't1' && !source.closed).length === 1)
      }
      elsewhere('fake-large')
      await until(() => app.button('fake-large')?.disabled === false)
      await settle()
      expect(asked(app)).toBe(1)
      typeInto(textarea(app), 'hi')
      expect(app.button('Send')?.disabled).toBe(false)
      // Settled: the page follows the reports again.
      elsewhere('fake-small')
      await until(() => app.button('fake-small')?.disabled === false)
      expect(asked(app)).toBe(1)
    })

    it('and a session that cannot be read keeps the choice until the next report', async () => {
      let readable = true
      const { app, release, elsewhere } = await picked(() => readable)
      await act(async () => release())
      await until(() => app.button('fake-small')?.disabled === false)
      readable = false
      elsewhere('fake-large')
      await settle()
      expect(app.button('fake-small')?.disabled).toBe(false)
      readable = true
      elsewhere('fake-large')
      await until(() => app.button('fake-large')?.disabled === false)
      await settle()
      expect(asked(app)).toBe(1)
    })

    it('and another page’s choice is followed, not undone', async () => {
      const app = await start('/projects/p1/threads/t1', answers())
      await until(ready(app))
      act(() => app.pushFrame('options', { thread_id: 't1', choices: holding('fake-small') }))
      await until(() => app.button('fake-small')?.disabled === false)
      await settle()
      expect(asked(app)).toBe(0)
      typeInto(textarea(app), 'hi')
      expect(app.button('Send')?.disabled).toBe(false)
    })

    it('unless it failed: the same model picked again is asked again', async () => {
      let failing = true
      const app = await start('/projects/p1/threads/t1', answers({
        model: () => failing ? Response.json({ code: 'SETTING_NOT_OFFERED', message: 'Not now.' }, { status: 422 }) : Response.json(holding('fake-small')),
      }))
      await until(ready(app))
      await choose(app, 'fake-large', 'fake-small')
      await until(() => app.text().includes('Not now.'))
      await settle()
      expect(asked(app)).toBe(1)
      failing = false
      await choose(app, 'fake-large', 'fake-small')
      await until(() => app.button('fake-small')?.disabled === false)
      await settle()
      expect(asked(app)).toBe(2)
    })
  })

  it('an effort the harness refuses goes back to the session’s, on the error line', async () => {
    const message = 'effort max was refused by the harness: effort not offered'
    const app = await start(
      '/projects/p1/threads/t1',
      answers({
        effort: () => Response.json({ code: 'SETTING_NOT_OFFERED', message }, { status: 422 }),
      }),
    )
    await until(ready(app))
    await choose(app, 'high', 'max')
    await until(() => app.text().includes(message))
    expect(app.button('high')).toBeDefined()
    expect(app.button('max')).toBeUndefined()
    expect(app.calls.filter((c) => c === 'PUT /api/threads/t1/session/effort')).toHaveLength(1)
  })

  it('a model the harness refuses goes back to the session’s, with its words', async () => {
    const message = 'model fake-small was refused by the harness: Usage credits are required'
    const app = await start(
      '/projects/p1/threads/t1',
      answers({
        model: () => Response.json({ code: 'SETTING_NOT_OFFERED', message }, { status: 422 }),
      }),
    )
    await until(ready(app))
    await choose(app, 'fake-large', 'fake-small')
    await until(() => app.text().includes(message))
    expect(app.button('fake-large')).toBeDefined()
    expect(app.button('fake-small')).toBeUndefined()
    expect(app.button('high')?.disabled).toBe(false)
  })
})
