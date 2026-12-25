// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import type { AgentMemory, MemoryNote } from '@/api/agent-reading'
import { answers } from '@/test/fake-daemon'
import { type Answer, type TestApp, startApp, typeInto, until } from '@/test/test-app'

let open: TestApp | null = null
afterEach(() => { open?.unmount(); open = null })

const note = (name: string, text: string, hash = `${name}-1`): MemoryNote => ({
  path: `projects/x/memory/${name}`, index: name === 'MEMORY.md', modified_at: '2026-12-20T10:00:00Z',
  size: text.length, state: 'text', text, hash,
})
const kept = (...notes: MemoryNote[]): AgentMemory => ({ home: '/home/aylul', keeping: 'here', notes, unread: [] })
const page = (over: Record<string, Answer>) => startApp('/aylul?settings=agents&agent=aylul', { ...answers(),
  'GET /api/aylul/providers': [{ slug: 'fixture-provider', name: 'Fixture', base_url: 'https://example.com',
    models: [{ id: 'fake-large', context_window: 200000 }], key_set: false, created_at: 'now', updated_at: 'now' }],
  'GET /api/aylul/agents': { project_id: 'home', agents: [{ slug: 'aylul', name: 'AYLUL',
    provider: 'fixture-provider', default_model: 'fake-large', deleted: false, created_at: 'now', updated_at: 'now' }] },
  'GET /api/aylul/agents/aylul/projects': { project_ids: [], revision: 0 },
  'GET /api/aylul/agents/aylul/told': { instructions: 'Your name is AYLUL.', added: null },
  ...over })
const area = () => document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Text of tea.md"]')
const press = (app: TestApp, name: string) => act(() => app.button(name)?.click())

it('a note that changed after it was read is shown, and written over only when the person says so', async () => {
  let there = note('tea.md', 'Likes tea')
  const app = (open = await page({
    'GET /api/aylul/agents/aylul/memory': () => Response.json(kept(there)),
    'PUT /api/aylul/agents/aylul/memory/note': async (request: Request) => {
      const { base, text } = await request.json() as { base: string; text: string }
      const { hash } = there as { hash: string }
      if (base !== hash) return Response.json({ outcome: 'changed', current: there })
      there = note('tea.md', text, 'tea.md-3')
      return Response.json({ outcome: 'corrected', hash: 'tea.md-3' })
    },
  }))
  await until(() => app.button('Read tea.md') !== undefined)
  press(app, 'Read tea.md')
  press(app, 'Correct')
  typeInto(area()!, 'Likes coffee')
  there = note('tea.md', 'Likes mint tea', 'tea.md-2')
  press(app, 'Save correction')
  await until(() => app.text().includes('Likes mint tea'))
  expect(area()?.value).toBe('Likes coffee')
  press(app, 'Put my text in its place')
  await until(() => area() === null)
  expect((app.bodies as { base: string }[]).map(body => body.base)).toEqual(['tea.md-1', 'tea.md-2'])
  expect(app.text()).toContain('Likes coffee')
})

it('text being written stays when its note leaves the folder', async () => {
  let memory = kept(note('tea.md', 'Likes tea'))
  const app = (open = await page({
    'GET /api/aylul/agents/aylul/memory': () => Response.json(memory),
    'PUT /api/aylul/agents/aylul/memory/note': () => Response.json({ outcome: 'changed', current: null }),
  }))
  await until(() => app.button('Read tea.md') !== undefined)
  press(app, 'Read tea.md')
  press(app, 'Correct')
  typeInto(area()!, 'Likes coffee')
  memory = kept()
  press(app, 'Save correction')
  await until(() => app.text().includes('no longer there'))
  expect(area()?.value).toBe('Likes coffee')
})

it('a half-written correction is left by its own Save or Cancel only', async () => {
  const app = (open = await page({
    'GET /api/aylul/agents/aylul/memory': kept(note('tea.md', 'Likes tea')),
    'PUT /api/aylul/agents/aylul': {},
  }))
  const escape = () => act(() => document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))
  await until(() => app.button('Read tea.md') !== undefined)
  press(app, 'Read tea.md')
  press(app, 'Correct')
  expect(document.activeElement).toBe(area())
  typeInto(area()!, 'Likes coffee')
  escape()
  expect(app.button('Back')?.disabled).toBe(true)
  press(app, 'Save agent')
  await until(() => app.bodies.length === 1 && app.button('Save agent') !== undefined)
  expect(area()?.value).toBe('Likes coffee')
  press(app, 'Cancel')
  expect(document.activeElement).toBe(app.button('Close tea.md'))
  escape()
  await until(() => document.querySelector('[role="dialog"]') === null)
})

it('forgetting asks once, says what it cannot undo, and takes the note off the page', async () => {
  let memory = kept(note('MEMORY.md', '- [Tea](tea.md)'), note('tea.md', 'Likes tea'))
  const app = (open = await page({
    'GET /api/aylul/agents/aylul/memory': () => Response.json(memory),
    'POST /api/aylul/agents/aylul/memory/forget': () => {
      memory = kept(note('MEMORY.md', ''))
      return Response.json({ outcome: 'forgotten' })
    },
  }))
  await until(() => app.button('Forget tea.md') !== undefined)
  press(app, 'Forget tea.md')
  expect(app.bodies).toEqual([])
  act(() => (document.activeElement as HTMLElement).click())
  expect(document.activeElement).toBe(app.button('Forget tea.md'))
  press(app, 'Forget tea.md')
  const question = document.querySelector('[role="group"][aria-label="Forget tea.md?"]')
  expect(question?.textContent).toContain('does not reach a conversation that already used the note')
  act(() => [...question!.querySelectorAll('button')].find(button => button.textContent === 'Forget')?.click())
  await until(() => app.button('Forget tea.md') === undefined)
  expect(app.bodies).toMatchObject([{ path: 'projects/x/memory/tea.md', base: 'tea.md-1' }])
  expect(app.button('Forget MEMORY.md')).toBeDefined()
})

it('what was not read is named, and never reads as nothing kept', async () => {
  const app = (open = await page({
    'GET /api/aylul/agents/aylul/memory': { ...kept(),
      unread: [{ path: 'projects/x/memory/away', reason: 'link', message: '' }] },
  }))
  await until(() => app.text().includes('projects/x/memory/away'))
  expect(app.text()).toContain('It leads to another place')
  expect(app.text()).not.toContain('It has kept no notes yet')
})
