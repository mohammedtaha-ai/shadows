// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest'
import type { RepositorySettings } from '@/api/repository-settings'
import { fakeChoices } from '@/test/contract-fixtures'
import { answers, noEnvironment } from '@/test/fake-daemon'
import { type Answer, startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; vi.restoreAllMocks() })

const SETTINGS = 'GET /api/projects/p1/repository-settings'
const ENVIRONMENT = 'GET /api/projects/p1/environment'
const TASK = '/projects/p1/workflows/w1/versions/1/tasks/1'
const none = { digest: null, accepted: false, refused: false, files: [] }
const asks: RepositorySettings = { digest: 'd', accepted: false, refused: false, files: [{ path: '.mcp.json', digest: 'a', problem: null, items: [] }], git: none }
const link = (section: string) => [...document.querySelectorAll('a')].find(one => one.getAttribute('href')?.includes(`section=${section}`))

async function open(url: string, given: Record<string, Answer>) {
  app = await startApp(url, { ...answers({ session: { ...fakeChoices, repository_settings: 'withheld' } }), ...given })
  return app
}

it('a conversation that opened without the project’s settings says so and leads to them', async () => {
  const page = await open('/projects/p1/threads/t1', { [SETTINGS]: asks })
  await until(() => page.text().includes('This conversation opened without the Claude Code settings'))
  expect(link('permissions')?.textContent).toBe('Look and answer')
})

it('is silent once the person refused them', async () => {
  const page = await open('/projects/p1/threads/t1', { [SETTINGS]: { ...asks, refused: true } })
  await until(() => page.calls.includes(SETTINGS) && page.button('fake-large') !== undefined)
  expect(link('permissions')).toBeUndefined()
})

it('a task names what waits for the person before it starts', async () => {
  const page = await open(TASK, {
    [SETTINGS]: asks,
    [ENVIRONMENT]: { ...noEnvironment, setup_waits: { digest: 's' } },
  })
  await until(() => link('environment') !== undefined && link('permissions') !== undefined)
  expect(page.text()).toContain('No task starts until you have read it')
})

it('a task says that Git’s programs keep it from starting, also after a no', async () => {
  const git = { digest: 'g', accepted: false, refused: false, files: [{ path: '.git/config', digest: 'a', problem: null, items: [] }] }
  const page = await open(TASK, { [SETTINGS]: { ...none, git } })
  await until(() => page.text().includes('No work starts here until you accept them.'))
  expect(link('permissions')?.textContent).toBe('Look and answer')
  page.unmount()
  const after = await open(TASK, { [SETTINGS]: { ...none, git: { ...git, refused: true } } })
  await until(() => after.text().includes('so no work starts here.'))
})

it('a task says when it could not be read whether something waits', async () => {
  const page = await open(TASK, { [ENVIRONMENT]: () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'no' }, { status: 500 }) })
  await until(() => page.text().includes('Whether a setup script waits for you could not be read.'))
})
