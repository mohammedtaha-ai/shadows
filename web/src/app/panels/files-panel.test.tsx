// @vitest-environment happy-dom
//
// The project's files on the page, against a folder that answers a save as Core does: over the text the
// person saw or not at all, and once for one command.

import { act } from 'react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { FileDifference, FolderGit, InventoryEntry, ProjectFile, SaveOutcome } from '@/api/code'
import type { Person } from '@/api/person'
import { projectFixture, toolCardEntry, toolCardFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type Answer, startApp, type TestApp, typeInto, until } from '@/test/test-app'

const CODE = '/api/projects/p1/code'
const DISK = 'const a = 1\nconst b = 2\nconst c = 3\n'

class Folder {
  readonly files = new Map<string, ProjectFile>()
  readonly saves: { command_id: string; path: string; base: string | null; text: string }[] = []
  readonly #answered = new Map<string, SaveOutcome>()
  /** The write happens and its answer never comes. */
  loseNextAnswer = false
  refuse: SaveOutcome | null = null
  git: FolderGit = { state: 'no_repository' }
  difference: FileDifference = { state: 'no_repository' }

  write(path: string, text: string, more: { read_only?: boolean } = {}) {
    this.files.set(path, { state: 'text', path, text, hash: `hash of ${text}`, size: text.length, line_endings: 'crlf', bom: false, final_newline: true, read_only: false, ...more })
  }
  text(path: string) {
    const file = this.files.get(path)
    return file?.state === 'text' ? file.text : null
  }
  #save(save: Folder['saves'][number]): SaveOutcome {
    if (this.refuse !== null) return this.refuse
    const now = this.files.get(save.path)
    if ((now?.state === 'text' ? now.hash : null) !== save.base) return { outcome: 'changed', current: now ?? { state: 'missing', path: save.path } }
    this.write(save.path, save.text)
    return { outcome: 'saved', hash: `hash of ${save.text}` }
  }
  routes(): Record<string, Answer> {
    const path = (request: Request) => new URL(request.url).searchParams.get('path')!
    return {
      [`GET ${CODE}/files`]: () => Response.json({
        entries: [
          { path: 'src', kind: 'directory', language: null, excluded_reason: null },
          ...[...this.files.keys()].map((name): InventoryEntry => ({ path: name, kind: 'file', language: null, excluded_reason: null })),
        ],
        generation: 1, next: null, state: 'ready',
      }),
      [`GET ${CODE}/file`]: (request: Request) => Response.json(this.files.get(path(request)) ?? { state: 'missing', path: path(request) }),
      [`GET ${CODE}/difference`]: () => Response.json(this.difference),
      [`GET ${CODE}/git`]: () => Response.json(this.git),
      [`PUT ${CODE}/file`]: async (request: Request) => {
        const save = await request.json() as Folder['saves'][number]
        this.saves.push(save)
        const outcome = this.#answered.get(save.command_id) ?? this.#save(save)
        this.#answered.set(save.command_id, outcome)
        if (this.loseNextAnswer) { this.loseNextAnswer = false; throw new TypeError('the connection closed') }
        return Response.json(outcome)
      },
    }
  }
}

let app: TestApp
let folder: Folder
beforeEach(() => {
  // happy-dom lays nothing out, and the list draws only the rows that fit.
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(600)
  folder = new Folder()
  folder.write('cart.ts', DISK)
  folder.write('src/pay.ts', 'pay()\n')
})
afterEach(() => { app.unmount(); localStorage.clear(); vi.restoreAllMocks() })

const start = async (url = '/projects/p1/threads/t1', routes: Record<string, Answer> = {}, person?: Person) => {
  app = await startApp(url, { ...answers(person === undefined ? {} : { person }), ...folder.routes(), ...routes }, person)
  await until(() => app.button('Side panel') !== undefined || app.button('اللوحة الجانبية') !== undefined)
}
const click = (name: string) => act(async () => { app.buttons(name).at(-1)!.click() })
const row = (path: string) => app.container.querySelector<HTMLElement>(`[role="treeitem"][title="${path}"]`)
const box = () => app.container.querySelector<HTMLTextAreaElement>('[data-open-file] textarea')
const pane = () => app.container.querySelector<HTMLElement>('[data-open-file]')
const status = () => pane()?.querySelector('footer [role="status"]')?.textContent ?? ''
const key = (target: Element, init: KeyboardEventInit) => act(async () => { target.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init })) })
const save = () => key(box()!, { key: 's', code: 'KeyS', ctrlKey: true })

/** A turn that ended shows its steps when it is pressed. */
async function openTurn() {
  await until(() => app.button('Ran 1 tool') !== undefined)
  await click('Ran 1 tool')
  await until(() => app.container.querySelector('[data-file-row]') !== null)
}

async function openFromList(path: string) {
  if (app.button('Close side panel') === undefined) { await click('Side panel'); await click('Files') }
  await until(() => row(path) !== null)
  await act(async () => { row(path)!.click() })
  await until(() => pane()?.dataset.openFile === path && !pane()!.textContent.includes('Reading the file'))
}

it('a file opened from the list is changed and saved over the text that was seen, once for one press', async () => {
  await start()
  await openFromList('cart.ts')
  expect(pane()!.textContent).toContain('commits nothing to git')
  typeInto(box()!, DISK.replace('2', '20'))
  expect(status()).toContain('Not saved')
  await act(async () => {
    const press = () => box()!.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 's', code: 'KeyS', ctrlKey: true }))
    press()
    press()
  })
  await until(() => status().startsWith('Saved'))
  expect(status()).toContain('Nothing was committed to git')
  expect(folder.text('cart.ts')).toBe(DISK.replace('2', '20'))
  expect(folder.saves).toHaveLength(1)
  expect(folder.saves[0]).toMatchObject({ path: 'cart.ts', base: `hash of ${DISK}` })
})

it('a folder still being listed shows its files once it is', async () => {
  let ready = false
  const listed = folder.routes()[`GET ${CODE}/files`] as () => Response
  await start('/projects/p1/threads/t1', { [`GET ${CODE}/files`]: () => ready ? listed() : Response.json({ entries: [], generation: 0, next: null, state: 'indexing' }) })
  await click('Side panel')
  await click('Files')
  await until(() => app.text().includes('Reading the folder…'))
  ready = true
  await until(() => row('cart.ts') !== null)
})

it('a save whose answer never came is the same save when it is pressed again', async () => {
  await start()
  await openFromList('cart.ts')
  typeInto(box()!, 'mine\n')
  folder.loseNextAnswer = true
  await save()
  await until(() => pane()!.textContent.includes('not known whether the save arrived'))
  await save()
  await until(() => status().startsWith('Saved'))
  expect(new Set(folder.saves.map(one => one.command_id)).size).toBe(1)
  expect(pane()!.querySelector('[role="alert"]')).toBeNull()
})

it('unsaved text outlives closing the file, another page and a reload, and stays with its project', async () => {
  await start()
  await openFromList('cart.ts')
  typeInto(box()!, 'half a thought\n')
  await click('Close the file')
  await until(() => app.text().includes('your text is kept on this device. It is not saved.'))
  expect(folder.saves).toHaveLength(0)
  app.unmount()

  const other = { ...projectFixture, id: 'p2', name: 'Other', slug: 'other' }
  const routes = { 'GET /api/projects': [projectFixture, other], 'GET /api/projects/p2/threads': [],
    ...Object.fromEntries(Object.entries(folder.routes()).map(([route, answer]) => [route.replace('/p1/', '/p2/'), answer])) }
  await start('/projects/p2/workspace', routes)
  await openFromList('cart.ts')
  await until(() => box()?.value === DISK)
  app.unmount()

  await start('/projects/p1/workspace', routes)
  await openFromList('cart.ts')
  await until(() => box()?.value === 'half a thought\n')
  expect(status()).toContain('kept on this device')
})

it('a file changed on disk is never written over unseen: both texts are shown, and the person chooses', async () => {
  await start()
  await openFromList('cart.ts')
  typeInto(box()!, 'mine\n')
  folder.write('cart.ts', 'theirs\n')
  await save()
  await until(() => app.button('Save mine over it') !== undefined)
  expect(document.activeElement).toBe(pane())
  expect(folder.text('cart.ts')).toBe('theirs\n')
  expect(pane()!.querySelector('[data-diff-frame]')!.textContent).toMatch(/theirs.*mine/s)

  await click('Go on editing mine')
  expect(box()!.value).toBe('mine\n')
  expect(document.activeElement).toBe(box())
  // Pressed again without looking: still nothing is written over.
  await save()
  await until(() => app.button('Save mine over it') !== undefined)
  expect(folder.text('cart.ts')).toBe('theirs\n')

  await click('Save mine over it')
  await until(() => folder.text('cart.ts') === 'mine\n')
  await until(() => status().startsWith('Saved'))
  expect(document.activeElement).toBe(box())
})

it('taking the text on disk sets the person’s own aside, to bring back', async () => {
  await start()
  await openFromList('cart.ts')
  typeInto(box()!, 'mine\n')
  folder.write('cart.ts', 'theirs\n')
  await save()
  await until(() => app.button('Take what is there') !== undefined)
  await click('Take what is there')
  await until(() => box()?.value === 'theirs\n')
  await click('Bring it back')
  await until(() => box()?.value === 'mine\n')
  await save()
  await until(() => folder.text('cart.ts') === 'mine\n')
})

it.each([
  [{ state: 'holds_secrets' }, 'holds secrets. It was not opened'],
  [{ state: 'too_large', size: 3 * 1024 * 1024, limit: 1024 * 1024 }, '3 MB, and the most opened here is 1 MB'],
  [{ state: 'binary', size: 9 }, 'not a text file'],
  [{ state: 'unreadable', reason: 'in_use', message: 'os error 32' }, 'Another program holds the file'],
] as const)('a file that is not opened says what it is: %o', async (content, words) => {
  folder.files.set('it.dat', { ...content, path: 'it.dat' })
  await start()
  await openFromList('it.dat')
  await until(() => pane()!.textContent.includes(words))
  expect(box()).toBeNull()
  expect(app.button('Save')).toBeUndefined()
})

it('a missing file named in a reply can be made', async () => {
  await start('/projects/p1/threads/t1', { 'GET /api/threads/t1/entries': [toolCardEntry('tool', 'Read', toolCardFixture({ target: 'docs/new.md', status: 'failed' }))] })
  await openTurn()
  await click('Open the file docs/new.md')
  await until(() => app.button('Make this file') !== undefined)
  await click('Make this file')
  expect(document.activeElement).toBe(box())
  typeInto(box()!, '# New\n')
  await save()
  await until(() => folder.text('docs/new.md') === '# New\n')
  expect(folder.saves[0]!.base).toBeNull()
})

it('a path in the conversation opens at its line, and closing goes back to it', async () => {
  await start('/projects/p1/threads/t1', { 'GET /api/threads/t1/entries': [toolCardEntry('tool', 'Read', toolCardFixture({ target: 'C:\\work\\demo\\cart.ts', lines: [2, 3] }))] })
  const name = 'Open the file cart.ts'
  await openTurn()
  await act(async () => { app.button(name)!.focus(); app.button(name)!.click() })
  await until(() => box() !== null)
  // Nothing is chosen, so the first key pressed takes no line away.
  expect([box()!.value.slice(0, box()!.selectionStart), box()!.selectionEnd]).toEqual(['const a = 1\n', box()!.selectionStart])
  expect(document.activeElement).toBe(box())
  // The first Escape frees Tab, the second closes; the panel was closed before, and is again.
  await key(box()!, { key: 'Escape' })
  expect(pane()).not.toBeNull()
  await key(box()!, { key: 'Escape' })
  await until(() => document.activeElement === app.button(name))
  expect(app.button('Close side panel')).toBeUndefined()
})

it('Tab indents until Escape frees it', async () => {
  folder.write('cart.ts', 'if (a) {\n    b()\n}\n')
  await start()
  await openFromList('cart.ts')
  box()!.setSelectionRange(0, 0)
  await key(box()!, { key: 'Tab' })
  expect(box()!.value).toBe('    if (a) {\n    b()\n}\n')
  await key(box()!, { key: 'Escape' })
  const tab = new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true })
  await act(async () => { box()!.dispatchEvent(tab) })
  expect(tab.defaultPrevented).toBe(false)
})

it('a refused save keeps the text and gives its reason in the page’s language, the system’s words under it', async () => {
  const person: Person = { name: null, aylul_calls_me: null, language: 'ar', theme: 'system', updated_at: null }
  await start('/projects/p1/threads/t1', {}, person)
  await click('اللوحة الجانبية')
  await click('الملفات')
  await until(() => row('cart.ts') !== null)
  await act(async () => { row('cart.ts')!.click() })
  await until(() => box() !== null)
  typeInto(box()!, 'mine\n')
  folder.refuse = { outcome: 'not_saved', reason: 'in_use', message: 'os error 32' }
  await save()
  await until(() => pane()!.querySelector('[role="alert"]') !== null)
  const alert = pane()!.querySelector('[role="alert"]')!
  expect(alert.textContent).toContain('برنامج آخر يفتح الملف')
  expect(alert.querySelector('details')!.textContent).toContain('os error 32')
  expect(box()!.value).toBe('mine\n')
})

const repository = (more: Partial<Extract<FolderGit, { state: 'repository' }>> = {}): FolderGit => ({
  state: 'repository', branch: 'main', commit: '0123456789abcdef', upstream: null, under_way: null, subfolder: null, changes: [], more: 0, ...more,
})

it('the folder’s branch, what is under way and its uncommitted files, one press from what changed', async () => {
  folder.git = repository({
    upstream: { name: 'origin/main', ahead: 2, behind: 1 }, under_way: 'merge',
    changes: [{ path: 'cart.ts', kind: 'conflicted', from: null }, { path: 'src/pay.ts', kind: 'renamed', from: 'src/old.ts' }],
  })
  folder.difference = { state: 'changed', added: 1, removed: 0, cut: false, hunks: [{ path: 'cart.ts', old_start: 1, new_start: 1, lines: [{ op: 'add', text: 'a new line' }] }] }
  await start()
  await click('Side panel')
  await click('Changes')
  const section = () => app.container.querySelector('[aria-label="Your folder"]')?.textContent ?? ''
  await until(() => section().includes('Ahead of origin/main by 2 and behind it by 1, as of the last fetch.'))
  expect(section()).toContain('A merge is under way.')
  expect(section()).toMatch(/cart\.ts.*In conflict.*pay\.ts.*was src\/old\.ts.*Renamed/s)
  await act(async () => { app.container.querySelector<HTMLElement>('[data-file-row="cart.ts"]')!.click() })
  await until(() => pane()?.textContent.includes('a new line') === true)
  // Closing goes back to the tab the file was opened from.
  await click('Close the file')
  await until(() => document.activeElement === app.container.querySelector('[data-file-row="cart.ts"]'))
})

it.each([
  [{ state: 'no_repository' }, 'not in a git repository'],
  [{ state: 'unread', reason: 'not_trusted', message: 'fatal: detected dubious ownership' }, 'could not be read. Git refuses this repository'],
  [repository({ branch: null }), 'A commit by itself, on no branch'],
] as const)('a folder without a branch to show says why: %o', async (git, words) => {
  folder.git = git
  await start()
  await click('Side panel')
  await click('Changes')
  await until(() => app.text().includes(words))
})

it('the folder is read again when a turn ends', async () => {
  folder.git = repository()
  await start()
  await click('Side panel')
  await click('Changes')
  await until(() => app.text().includes('Every file is as in the last commit.'))
  const project = app.sources.find(source => source.url.includes('/projects/p1/events'))!
  await act(async () => project.caughtUp(0))
  folder.git = repository({ changes: [{ path: 'made.ts', kind: 'untracked', from: null }] })
  await act(async () => project.durable(1, 'OperationCompleted', 'op1', {}))
  await until(() => app.text().includes('made.ts'))
})

it('a conversation never opened before starts with its project’s panels', async () => {
  await start('/projects/p1/workspace')
  await openFromList('cart.ts')
  app.unmount()
  await start('/projects/p1/threads/t1')
  await until(() => pane()?.dataset.openFile === 'cart.ts')
})
