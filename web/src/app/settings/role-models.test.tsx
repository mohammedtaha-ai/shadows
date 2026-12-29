// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null })

const M3 = 'provider:minimax/MiniMax-M3'
const none = { planner: null, designer: null, executor: null }

it('executors are set to a saved provider’s model for every project', async () => {
  const sent: { project_id: string | null; choice: unknown }[] = []
  const a = app = await startApp('/?settings=role-models', {
    ...answers(),
    'GET /api/harnesses/claude-code/catalog': { harness: 'claude-code', models: [
      { id: 'haiku', label: 'Haiku', description: null, efforts: [], provider: null },
      { id: M3, label: 'MiniMax-M3', description: null, efforts: [], provider: 'MiniMax' },
    ] },
    'GET /api/role-models': () => Response.json({ general: { ...none, executor: sent.at(-1)?.choice ?? null }, project: null }),
    'PUT /api/role-models/executor': async (request: Request) => {
      sent.push(await request.json())
      return Response.json({ general: { ...none, executor: sent.at(-1)!.choice }, project: null })
    },
  })
  const pick = (label: string, value: string) => {
    const select = document.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`)!
    act(() => { select.value = value; select.dispatchEvent(new Event('change', { bubbles: true })) })
  }
  const row = () => [...document.querySelectorAll<HTMLButtonElement>('button[aria-expanded]')].find(b => b.textContent?.startsWith('Executors'))
  await until(() => row() !== undefined)
  act(() => row()!.click())
  await until(() => document.querySelector('option[value="claude-code"]') !== null)
  pick('Executors CLI', 'claude-code')
  await until(() => document.querySelector(`optgroup[label="MiniMax"] option[value="${M3}"]`) !== null)
  pick('Executors model', M3)
  await until(() => a.button('Save')?.disabled === false)
  act(() => a.button('Save')!.click())
  await until(() => row()?.textContent?.includes('Claude Code · MiniMax-M3 (MiniMax)') === true)
  expect(sent).toMatchObject([{ project_id: null, choice: { harness: 'claude-code', model: M3, effort: null } }])
})
