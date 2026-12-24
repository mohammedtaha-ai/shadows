// @vitest-environment happy-dom
//
// A saved provider's models beside the account's, and a usage limit that offers them.
import { act } from 'react'
import { expect, it } from 'vitest'
import { choice, completedOperation, fakeChoices } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { ready, start } from '@/test/composer'
import { menuItem, until } from '@/test/test-app'

const M3 = 'provider:minimax/MiniMax-M3'
const session = {
  ...fakeChoices, started: true,
  models: [...fakeChoices.models, { ...choice(M3, 'MiniMax-M3'), provider: 'MiniMax' }],
}

it('a limit that stopped the turn offers a saved provider, by its real model names, and says the conversation moves', async () => {
  let asked: unknown
  const app = await start('/projects/p1/threads/t1', {
    ...answers({ session, operations: [{ ...completedOperation(null), status_kind: 'Failed', limit: { account: null, reported: true, resets_at: 1 } }] }),
    'PUT /api/threads/t1/session/model': async (request: Request) => {
      asked = await request.json()
      return Response.json({ ...session, efforts: [], current: { ...session.current, model: M3, effort: null } })
    },
  })
  await until(ready(app))
  await until(() => app.button('Go on with another model') !== undefined)
  act(() => app.button('Go on with another model')!.click())
  await until(() => menuItem('MiniMax-M3') !== undefined)
  const menu = document.querySelector('[role="menu"]')!
  expect(menu.textContent).toContain('Your Claude Code account')
  expect(menu.textContent).toContain('Moves this conversation')
  act(() => menuItem('MiniMax-M3')!.click())
  await until(() => asked !== undefined)
  expect(asked).toEqual({ model: M3 })
})
