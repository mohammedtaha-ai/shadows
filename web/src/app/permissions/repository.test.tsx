// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import type { RepositorySettings } from '@/api/repository-settings'
import { answers } from '@/test/fake-daemon'
import { type Answer, startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; vi.restoreAllMocks() })

const ROUTE = '/api/projects/p1/repository-settings'
const asked = (given: Partial<RepositorySettings> = {}, command = 'node setup.js'): RepositorySettings => ({
  digest: 'shown', accepted: false, refused: false, ...given,
  files: given.files ?? [
    { path: '.claude/settings.json', digest: 'a', problem: null, items: [
      { kind: 'permission', name: 'allow', rule: 'Bash(git push:*)' },
      { kind: 'hook', event: 'SessionStart', matcher: null, command },
    ] },
    { path: '.mcp.json', digest: 'b', problem: null, items: [{ kind: 'server', name: 'notes', command: 'npx notes', env: ['NOTES_KEY'] }] },
  ],
  git: given.git ?? { digest: null, accepted: false, refused: false, files: [] },
})

async function open(settings: RepositorySettings, put?: Answer) {
  let now = settings
  app = await startApp('/projects/p1/settings?section=permissions', {
    ...answers(),
    [`GET ${ROUTE}`]: () => Response.json(now),
    [`PUT ${ROUTE}`]: put ?? (async (request: Request) => {
      const { refuse } = await request.json() as { refuse: boolean }
      now = { ...now, accepted: !refuse, refused: refuse }
      return Response.json(now)
    }),
  })
  await until(() => part().textContent!.includes('.claude'))
  return { app, change: (next: RepositorySettings) => { now = next } }
}
const part = () => document.querySelector('section[aria-labelledby="repository-asks"]')!
const says = () => part().textContent!.replace(/[\u2066-\u2069]/g, '')

it('shows each program with its command before a yes to exactly those files', async () => {
  const { app } = await open(asked())
  expect(says()).toContain('Not loaded.')
  expect(says()).toContain('Runs a command when a conversation opensnode setup.js')
  expect(says()).toContain('Starts the server notesnpx notesIt gets the variables NOTES_KEY')
  expect(says()).toContain('Lets the agent do this without asking youBash(git push:*)')
  act(() => app.button('Accept and load')!.click())
  await until(() => says().includes('You accepted this.'))
  expect(app.bodies).toEqual([{ command_id: expect.any(String), digest: 'shown', refuse: false }])
  // The same yes is taken back where it was given.
  act(() => app.button('Stop loading it')!.click())
  await until(() => says().includes('You refused this.'))
  expect(app.bodies.at(-1)).toMatchObject({ digest: 'shown', refuse: true })
  expect(app.button('Accept after all')).toBeDefined()
})

it('shows the files again when they changed under the answer', async () => {
  const { app, change } = await open(asked(), () => {
    change(asked({ digest: 'newer' }, 'node other.js'))
    return Response.json({ code: 'SETTING_NOT_OFFERED', message: 'the files are others by now' }, { status: 422 })
  })
  act(() => app.button('Accept and load')!.click())
  await until(() => says().includes('node other.js'))
  expect(says()).toContain('your answer was not saved')
  expect(says()).toContain('Not loaded.')
})

it('asks about the programs of Git apart, and a yes to them says nothing of the other files', async () => {
  const git = { digest: 'git-shown', accepted: false, refused: false, files: [{ path: '.git/config', digest: 'g', problem: null, items: [
    { kind: 'git_program' as const, name: 'filter.pack.clean', command: 'node pack.js %f' }] }] }
  const { app } = await open(asked({ git }), async (request: Request) => Response.json(asked({ git: { ...git, accepted: (await request.json() as { digest: string }).digest === 'git-shown' } })))
  const own = () => document.querySelector('section[aria-labelledby="git-asks"]')!.textContent!
  expect(own()).toContain('No work starts in this folder until you accept these programs.')
  expect(own()).toContain('Runs when a file is saved into Gitnode pack.js %ffilter.pack.clean')
  act(() => app.button('Accept these programs')!.click())
  await until(() => own().includes('You accepted this. Git runs these programs here.'))
  expect(app.bodies).toEqual([{ command_id: expect.any(String), digest: 'git-shown', refuse: false }])
  expect(says()).toContain('Not loaded.')
})

it('offers no answer while a file cannot be read', async () => {
  const { app } = await open(asked({ digest: null, files: [{ path: '.claude/settings.json', digest: null, problem: 'not_json', items: [] }] }))
  expect(says()).toContain('The file is not valid JSON.')
  expect(says()).toContain('Mend that file first')
  expect(app.button('Accept and load')).toBeUndefined()
  expect(app.button('Refuse')).toBeUndefined()
})
