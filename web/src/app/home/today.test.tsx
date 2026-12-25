// @vitest-environment happy-dom
//
// The day's page over the real routes: what needs the person, what stopped and what works, each said
// once and opened at its exact place, and "all clear" never said of a reading that has a hole in it.
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'
import { invalidatePermissions } from '@/api/permissions'
import type { Person } from '@/api/person'
import { projectsQuery } from '@/api/projects'
import type { ProjectExecution } from '@/api/runs'
import { standingQuery } from '@/api/standing'
import { entryOfKind, projectFixture, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { at, lost, open as unsettled, reading, secondsAgo, stands, stopped, task, waits, works } from '@/test/standing-fixtures'
import { startApp, until, type Answer, type TestApp } from '@/test/test-app'

const english: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const arabic: Person = { ...english, language: 'ar' }
const second = { ...projectFixture, id: 'p2', slug: 'second', name: 'Second' }
/** The hidden project that holds the assistant's conversations. */
const hidden = { ...projectFixture, id: 'home', slug: 'home', name: 'Home', assistant: true }
const options = [{ option_id: 'allow', name: 'Allow once', kind: 'allow_once' }, { option_id: 'reject', name: 'Reject', kind: 'reject_once' }]
const permission = (request_id: string, thread_id: string, title: string, agent = 'work') =>
  ({ request_id, thread_id, agent, title, options, asked_at: '2026-11-01T12:00:00Z' })
const asked = (request_id: string, thread_id: string, title: string, ordinal: number) =>
  ({ ...entryOfKind(`entry-${request_id}`, 'PermissionAsked', title), thread_id, ordinal, card: { request_id, options } })
const asks = (request_id: string, thread_id: string, title: string, agent = 'Planner', group_id: string | null = null) =>
  waits('permission', title, { agent, at: at({ request_id, thread_id, group_id }) })
const run = (id: string, number: number, title: string, over: Partial<ProjectExecution> = {}): ProjectExecution => ({
  id, harness: 'claude-code', model: 'fake-large', number: 1, started_at: '2026-11-01T12:00:00Z', ended_at: '2026-11-01T12:10:00Z', state: 'committed',
  task: number, task_title: title, plan_title: 'Paint', thread_id: 'e1', version: 1, workflow_id: 'w1', ...over,
})
const fails = (message: string) => () => Response.json({ code: 'STORAGE_UNAVAILABLE', message }, { status: 500 })

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; vi.restoreAllMocks() })

async function open(person: Person, overrides: Record<string, Answer> = {}, url = '/today') {
  return app = await startApp(url, {
    ...answers({ person }),
    'GET /api/aylul/permissions': [],
    'GET /api/projects/p1/executions': [],
    'GET /api/projects/p2/executions': [],
    'GET /api/projects/p2/threads': [],
    'GET /api/projects/home/threads': [],
    ...overrides,
  }, person)
}
const page = () => document.querySelector('main') as HTMLElement
const said = () => page().textContent ?? ''
const section = (name: string) => page().querySelector<HTMLElement>(`section[aria-label="${name}"]`)
const titles = (name: string) => [...section(name)?.querySelectorAll('li a bdi[dir="auto"].font-medium') ?? []].map(title => title.textContent)
const button = (label: string) => [...page().querySelectorAll('button')].find(one => one.textContent === label)
const linkTo = (title: string) => [...page().querySelectorAll<HTMLAnchorElement>('a')].find(link => link.textContent?.includes(title))
const hrefOf = (title: string) => linkTo(title)?.getAttribute('href')

const languages = [
  { language: 'English', person: english, needs: 'Needs you', stoppedTitle: 'Stopped', working: 'Working', open: 'Not settled yet', finished: 'Finished lately',
    retry: 'Retry', clear: 'All clear as of', reading: 'Reading how your projects stand…', unread: 'How your projects stand could not be read.',
    parts: 'Some parts could not be read: proposals (Second)', old: 'The newest reading failed.', today: 'Today', firstProject: 'Create your first project',
    noCommit: 'Ended without a commit', quiet: 'Quiet since ', count: 'Needs you: 2', request: 'Permission request', committed: 'Committed' },
  { language: 'Arabic', person: arabic, needs: 'يحتاج إليك', stoppedTitle: 'توقّف', working: 'قيد التنفيذ', open: 'لم يُحسم بعد', finished: 'انتهى حديثًا',
    retry: 'إعادة المحاولة', clear: 'كل شيء على ما يرام حتى', reading: 'جارٍ قراءة حال مشاريعك…', unread: 'تعذّرت قراءة حال مشاريعك.',
    parts: 'تعذّرت قراءة بعض الأجزاء: الاقتراحات (Second)', old: 'وتعذّرت القراءة بعده.', today: 'اليوم', firstProject: 'أنشئ مشروعك الأول',
    noCommit: 'انتهى دون حفظ عمله', quiet: 'صامت منذ ', count: 'يحتاج إليك: 2', request: 'طلب إذن', committed: 'حُفظ عملها' },
]

it.each(languages)('says all is clear only once everything was read, in $language', async t => {
  const asked: ((response: Response) => void)[] = []
  await open(t.person, { 'GET /api/standing': () => new Promise<Response>(resolve => { asked.push(resolve) }) })
  await until(() => said().includes(t.reading) && asked.length === 1)
  expect(said()).not.toContain(t.clear)
  await act(async () => asked[0]!(Response.json(reading([stands(projectFixture), stands(second, { unread: [lost('proposals')] })]))))
  // One part of one project is missing: it is named, and nothing is called clear.
  await until(() => said().includes(t.parts))
  expect(said()).not.toContain(t.reading)
  expect(said()).not.toContain(t.clear)
  act(() => button(t.retry)!.click())
  await until(() => asked.length === 2)
  await act(async () => asked[1]!(Response.json(reading([stands(projectFixture), stands(second)]))))
  await until(() => said().includes(t.clear))
  expect(document.documentElement.dir).toBe(t.person === arabic ? 'rtl' : 'ltr')
})

it.each(languages)('tells a reading that failed from an old one, and keeps the old rows, in $language', async t => {
  let down = true
  const a = await open(t.person, { 'GET /api/standing': () => down ? fails('The daemon is away.')() : Response.json(reading([stands(projectFixture, { waiting: [waits('question', 'Which store first?')] })])) })
  await until(() => said().includes(t.unread) && said().includes('The daemon is away.'))
  expect(said()).not.toContain(t.clear)
  down = false
  act(() => button(t.retry)!.click())
  await until(() => titles(t.needs)[0] === 'Which store first?')
  expect(said()).not.toContain(t.unread)
  down = true
  await act(async () => { await a.queryClient.refetchQueries(standingQuery) })
  await until(() => said().includes(t.old))
  expect(titles(t.needs)).toEqual(['Which store first?'])
  expect(said()).not.toContain(t.unread)
})

it.each([
  ['a quiet agent', { working: [works('Count the parts', { quiet: true, last_sign_at: secondsAgo(1200) })] }],
  ['a stop', { stopped: [stopped('other', 'Paint the page')] }],
  ['work that no longer holds', { unsettled: [unsettled('no_longer_holds', 'Paint the page')] }],
  ['a check that did not pass', { unsettled: [unsettled('checks_not_passed', 'Paint the page')] }],
  ['a finished work nobody decided on', { waiting: [waits('result', 'Paint the page', { agent: 'Executor' })] }],
  ['a finished work something keeps out', { waiting: [waits('result', 'Paint the page', { agent: 'Executor', held: { kind: 'conflict', files: ['src/page.ts'] } })] }],
  ['finished works that could not be read', { unread: [lost('works')] }],
])('never says all is clear beside %s', async (_, over) => {
  await open(english, { 'GET /api/standing': reading([stands(projectFixture, over)]) })
  await until(() => said().includes('As of '))
  expect(said()).not.toContain('All clear')
})

it('says what stopped long ago beside all clear, and nothing of it as new', async () => {
  await open(english, { 'GET /api/standing': reading([stands(projectFixture, { older_stopped: 3 })]) })
  await until(() => said().includes('apart from what stopped more than 14 days ago: 3.'))
})

it.each(languages)('tells each thing in the list it belongs to, once, in $language', async t => {
  await open(t.person, {
    'GET /api/standing': reading([
      stands(projectFixture, {
        waiting: [waits('plan', 'Paint the shop', { at: at({ workflow_id: 'w2', version: 1 }), since: secondsAgo(90_000) }), waits('question', 'Which store first?')],
        stopped: [stopped('no_commit', 'Paint the page'), stopped('sign_in', 'Read the docs', { at: task(2, 'a2') })],
        working: [works('Wire the form', { at: task(3, 'a3') })],
        unsettled: [unsettled('to_judge', 'Store the form', { at: task(4, 'a4') })],
      }),
    ]),
    'GET /api/projects/p1/executions': [
      run('a1', 1, 'Paint the page', { state: 'failed' }), run('a4', 4, 'Store the form'), run('a5', 5, 'Draw the logo'), run('a0', 5, 'Draw the logo', { state: 'failed', started_at: '2026-10-01T12:00:00Z' }),
    ],
  })
  await until(() => titles(t.finished).length === 1)
  // What stops an agent comes first, though the plan has waited longer; what keeps an account out is the first stop.
  expect(titles(t.needs)).toEqual(['Which store first?', 'Paint the shop'])
  expect(titles(t.stoppedTitle)).toEqual(['Read the docs', 'Paint the page'])
  expect(section(t.stoppedTitle)!.textContent).toContain(t.noCommit)
  expect(titles(t.working)).toEqual(['Wire the form'])
  expect(titles(t.open)).toEqual(['Store the form'])
  // Only the run no other list tells of, and only its last attempt; a commit is told as a commit.
  expect(titles(t.finished)).toEqual(['Draw the logo'])
  expect(section(t.finished)!.textContent).toContain(t.committed)
})

it('says why each thing stopped, and keeps the recorded reason under a fold, left to right', async () => {
  const later = Math.floor(Date.now() / 1000) + 7200
  await open(arabic, {
    'GET /api/standing': reading([stands(projectFixture, { stopped: [
      stopped('sign_in', 'اقرأ المستندات', { reason: 'Failed to authenticate. API Error: 401', at: task(1) }),
      stopped('limit', 'اكتب الاختبارات', { resets_at: later, at: task(2, 'a2') }),
      stopped('restart', 'ارسم الشعار', { at: task(3, 'a3') }),
    ] })]),
  })
  await until(() => section('توقّف') !== null)
  const rows = [...section('توقّف')!.querySelectorAll('li')].map(row => row.textContent ?? '')
  expect(rows[0]).toContain('تسجيل')
  expect(rows[1]).toContain('حد الاستخدام حتى')
  expect(rows[2]).toContain('إعادة التشغيل')
  const fold = section('توقّف')!.querySelector('details')!
  expect(fold.open).toBe(false)
  expect(fold.querySelector('p')?.getAttribute('dir')).toBe('ltr')
  expect(fold.querySelector('p')?.textContent).toBe('Failed to authenticate. API Error: 401')
  // The label and an Arabic title that names an English file each take their own direction.
  const link = section('توقّف')!.querySelector('li a')!
  expect(link.querySelector('bdi[dir="ltr"]')?.textContent).toBe('T1')
  expect(link.querySelector('bdi[dir="auto"]')?.textContent).toBe('اقرأ المستندات')
})

it('names the first files an agent wrote outside its folder and counts the rest, in a row that still opens its task', async () => {
  const paths = ['a', 'b', 'c', 'd', 'e'].map(name => `C:/of-the-person/${name}.txt`)
  await open(arabic, {
    'GET /api/standing': reading([stands(projectFixture, { stopped: [stopped('no_commit', 'Sort the list', { wrote_outside: paths })] })]),
  })
  await until(() => hrefOf('Sort the list') !== undefined)
  const row = linkTo('Sort the list')!.textContent
  expect(row).toContain('كتب أيضًا خارج المكان المحدد له:')
  expect(row).toContain(paths[2])
  expect(row).not.toContain(paths[3])
  expect(row).toContain('وغيرها: 2')
})

it('opens each row at the exact place it is dealt with', async () => {
  await open(english, {
    'GET /api/standing': reading([stands(projectFixture, {
      waiting: [
        waits('question', 'Which store first?', { at: at({ thread_id: 't9', item_id: 'q1' }) }), asks('r1', 't8', 'Delete the build'), asks('r2', 'm1', 'Read a file', 'alpha', 'g1'),
        waits('vision', 'Sell books', { at: at({ thread_id: 't9', item_id: 'v1' }) }), waits('plan', 'Paint the shop', { at: at({ workflow_id: 'w2', version: 1, thread_id: 't9' }) }),
        waits('conflict', 'The form is elsewhere', { at: task(3, 'a3') }),
      ],
      stopped: [stopped('no_commit', 'Paint the page', { at: task(1, 'a7') })],
    })]),
  })
  await until(() => section('Stopped') !== null)
  expect(hrefOf('Which store first?')).toBe('/projects/p1/threads/t9')
  expect(hrefOf('Delete the build')).toBe('/projects/p1/threads/t8#permission-r1')
  expect(hrefOf('Read a file')).toBe('/aylul/groups/g1#permission-r2')
  expect(hrefOf('Sell books')).toBe('/projects/p1/waiting#v1')
  expect(hrefOf('Paint the shop')).toBe('/projects/p1/workflows/w2')
  expect(hrefOf('The form is elsewhere')).toBe('/projects/p1/workflows/w1/versions/1/tasks/3#attempt-a3')
  expect(hrefOf('Paint the page')).toBe('/projects/p1/workflows/w1/versions/1/tasks/1#attempt-a7')
})

it.each([
  { person: english, needs: 'Needs you', decide: 'Finished work waits for your decision', held: 'Finished work is not in your files yet: your own edits are in the way', part: 'finished works (Demo)' },
  { person: arabic, needs: 'يحتاج إليك', decide: 'عمل منتهٍ ينتظر قرارك', held: 'عمل منتهٍ لم يدخل ملفاتك بعد: تعديلاتك أنت في طريقه', part: 'الأعمال المنتهية (Demo)' },
])('tells a finished work that waits from one that something keeps out, in $person.language', async t => {
  await open(t.person, { 'GET /api/standing': reading([stands(projectFixture, {
    waiting: [
      waits('result', 'Paint the page', { agent: 'Executor', at: task(1, 'a7') }),
      waits('result', 'Wire the form', { agent: 'Executor', at: { ...at({ thread_id: 't4' }), work_id: 'work4' }, held: { kind: 'your_edits', files: ['src/page.ts'] } }),
    ],
    unread: [lost('works')],
  })]) })
  await until(() => titles(t.needs).length === 2)
  expect(linkTo('Paint the page')!.textContent).toContain(t.decide)
  expect(hrefOf('Paint the page')).toBe('/projects/p1/workflows/w1/versions/1/tasks/1#attempt-a7')
  expect(linkTo('Wire the form')!.textContent).toContain(t.held)
  expect(hrefOf('Wire the form')).toBe('/projects/p1/works/work4')
  expect(said()).toContain(t.part)
})

it('shows what a newer Core tells of as a plain row, and the rest of the day beside it', async () => {
  const newer = 'from_a_newer_core' as never
  await open(english, { 'GET /api/standing': reading([stands(projectFixture, {
    waiting: [
      waits(newer, 'Choose a name', { at: at({ thread_id: 't4' }) }), waits('question', 'Which store first?'),
      waits('result', 'Wire the form', { agent: 'Executor', at: task(5), held: { kind: newer } }),
    ],
    stopped: [stopped(newer, 'Read the docs')], unsettled: [unsettled(newer, 'Store the form', { at: task(2, 'a2') })], unread: [lost(newer)],
  })]) })
  await until(() => titles('Needs you').length === 3)
  expect(linkTo('Choose a name')!.textContent).toContain('Waits for you')
  expect(linkTo('Wire the form')!.textContent).toContain('Finished work is not in your files yet')
  expect(hrefOf('Choose a name')).toBe('/projects/p1/threads/t4')
  expect(linkTo('Read the docs')!.textContent).toContain('Failed')
  expect(linkTo('Store the form')!.textContent).toContain('Not settled yet')
  expect(said()).toContain('something this page does not know')
  expect(said()).not.toContain('All clear')
})

it.each(languages)('says since when an agent is quiet and what it was doing, in $language', async t => {
  await open(t.person, { 'GET /api/standing': reading([stands(projectFixture, { working: [
    works('Wire the form', { at: task(2, 'a2') }), works('Count the parts', { quiet: true, last_sign_at: secondsAgo(1200), doing: 'cargo test --workspace' }),
  ] })]) })
  await until(() => titles(t.working).length === 2)
  const [first] = section(t.working)!.querySelectorAll('li')
  expect(first!.textContent).toContain('Count the parts')
  expect(first!.textContent).toContain(t.quiet)
  expect(first!.textContent).toContain('cargo test --workspace')
})

it('groups a long list by project, after what holds an agent up', async () => {
  const later = (project: string) => Array.from({ length: 5 }, (_, index) => waits('decision', `${project} choice ${index}`, { at: at({ item_id: `${project}${index}` }) }))
  await open(english, {
    'GET /api/projects': [projectFixture, second],
    'GET /api/standing': reading([stands(projectFixture, { waiting: later('Demo') }), stands(second, { waiting: [...later('Second'), waits('question', 'Which store first?', { at: at({ thread_id: 't5' }) })] })]),
  })
  await until(() => titles('Needs you').length === 11)
  expect(titles('Needs you')[0]).toBe('Which store first?')
  expect(section('Demo')!.querySelectorAll('li')).toHaveLength(5)
  expect(section('Second')!.querySelectorAll('li')).toHaveLength(5)
})

it('answers a one-time permission in place and goes to the next row, leaving a lasting one to its card', async () => {
  let standing = reading([stands(projectFixture, { waiting: [asks('r1', 't1', 'Delete the old build'), asks('r2', 't1', 'Run every test'), waits('question', 'Which store first?', { at: at({ thread_id: 't9' }) })] })])
  const lasting = [{ option_id: 'always', name: 'Always allow', kind: 'allow_always' }, options[0]]
  const a = await open(english, {
    'GET /api/standing': () => Response.json(standing),
    'GET /api/aylul/permissions': [permission('r1', 't1', 'Delete the old build'), { ...permission('r2', 't1', 'Run every test'), options: [lasting[0]] }],
    'POST /api/threads/t1/session/permissions/r1': () => {
      standing = reading([stands(projectFixture, { waiting: standing.projects[0]!.waiting.slice(1) })])
      return Response.json({ request_id: 'r1', option_id: 'allow' })
    },
  })
  await until(() => a.button('Allow once: Delete the old build') !== undefined)
  expect(a.button('Reject: Delete the old build')).toBeDefined()
  expect(said()).not.toContain('Always allow')
  expect([...page().querySelectorAll('button')].filter(one => one.textContent === 'Allow once')).toHaveLength(1)
  act(() => { a.button('Allow once: Delete the old build')!.focus(); a.button('Allow once: Delete the old build')!.click() })
  await until(() => titles('Needs you').length === 2)
  expect(a.bodies).toContainEqual(expect.objectContaining({ option_id: 'allow' }))
  await until(() => document.activeElement?.textContent?.includes('Run every test') === true)
})

it.each(languages)('counts what waits the same on the page and on its own row of the sidebar, in $language', async t => {
  await open(t.person, {
    'GET /api/projects': [projectFixture, second],
    'GET /api/standing': reading([stands(projectFixture, { waiting: [asks('r1', 't1', 'Delete the old build')] }), stands(second, { waiting: [waits('vision', 'Sell books', { at: at({ item_id: 'v1' }) })] })]),
  })
  await until(() => titles(t.needs).length === 2)
  expect(section(t.needs)!.querySelector('header')!.textContent).toBe(`${t.needs}2`)
  const row = document.querySelector('#app-sidebar a[href="/today"]')!
  expect(row.textContent).toBe(`${t.today}2`)
  expect(row.querySelector('[role="img"]')?.getAttribute('aria-label')).toBe(t.count)
  expect(row.getAttribute('aria-current')).toBe('page')
})

it('marks the day in the sidebar from any page: a stop when nothing waits, and never a count that hides a hole', async () => {
  let standing = reading([stands(projectFixture, { stopped: [stopped('sign_in', 'Read the docs')] })])
  const a = await open(english, { 'GET /api/standing': () => Response.json(standing) }, '/projects')
  const names = () => [...document.querySelectorAll('#app-sidebar a[href="/today"] [role="img"]')].map(mark => mark.getAttribute('aria-label'))
  await until(() => names()[0] === 'Stopped: signed out')
  standing = reading([stands(projectFixture, { waiting: [waits('question', 'Which store first?')], unread: [lost('runs')] })])
  await act(async () => { await a.queryClient.refetchQueries(standingQuery) })
  await until(() => names().length === 2)
  expect(names()).toEqual(['Needs you', 'Some parts could not be read.'])
  expect(document.querySelector('#app-sidebar a[href="/today"]')!.textContent).toBe('Today1')
})

it.each(languages)('shows the assistant’s request to a person without a project, in $language', async t => {
  let waiting = [asks('r1', 'home-thread', 'Read your calendar', 'aylul')]
  const a = await open(t.person, {
    'GET /api/projects': [hidden],
    'GET /api/standing': () => Response.json(reading([stands(hidden, { assistant: true, waiting })])),
  })
  await until(() => hrefOf('Read your calendar') === '/projects/home/threads/home-thread#permission-r1')
  // The first project is still offered, under what waits.
  expect(said()).toContain(t.firstProject)
  // Settled elsewhere: the hidden project's own stream says so.
  const stream = a.sources.find(source => new URL(source.url).pathname === '/api/projects/home/events')!
  act(() => stream.caughtUp(0))
  waiting = []
  act(() => stream.durable(1, 'PermissionsChanged', null, { request_id: 'r1', state: 'answered' }))
  await until(() => linkTo('Read your calendar') === undefined)
})

it('keeps the projects already read when a refresh of them fails', async () => {
  let down = false
  const a = await open(english, { 'GET /api/projects': () => down ? fails('Projects are away.')() : Response.json([projectFixture]) }, '/projects')
  await until(() => said().includes('Demo'))
  down = true
  await act(async () => { await a.queryClient.refetchQueries(projectsQuery) })
  await until(() => said().includes('Projects are away.'))
  expect(said()).toContain('Demo')
})

it.each(languages)('opens each of two conversations at its own request, and comes back to its row, in $language', async t => {
  vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {})
  const planner = { ...threadFixture, id: 't1', project_id: 'p1', title: 'Plan the page' }
  const chat = { ...threadFixture, id: 't2', project_id: 'home', title: 'Morning chat' }
  const a = await open(t.person, {
    'GET /api/projects': [projectFixture, hidden],
    'GET /api/projects/home/threads': [chat],
    'GET /api/projects/home/conversation-roles': { default_role: 'planner', roles: [] },
    'GET /api/threads/t1': planner, 'GET /api/threads/t2': chat,
    'GET /api/threads/t2/operations': [], 'GET /api/threads/t2/anchor': { anchor: null },
    'GET /api/standing': reading([
      stands(projectFixture, { waiting: [asks('r1', 't1', 'Delete the old build')] }),
      stands(hidden, { assistant: true, waiting: [asks('r2', 't2', 'Read your calendar', 'aylul'), asks('r3', 't2', 'Read your mail', 'aylul')] }),
    ]),
    'GET /api/aylul/permissions': [
      permission('r1', 't1', 'Delete the old build'),
      permission('r2', 't2', 'Read your calendar', 'aylul'),
      permission('r3', 't2', 'Read your mail', 'aylul'),
    ],
    'GET /api/threads/t1/entries': [asked('r1', 't1', 'Delete the old build', 1)],
    'GET /api/threads/t2/entries': [asked('r2', 't2', 'Read your calendar', 1), asked('r3', 't2', 'Read your mail', 2)],
  })
  for (const [title, path] of [
    ['Read your mail', '/projects/home/threads/t2'],
    ['Delete the old build', '/projects/p1/threads/t1'],
    ['Read your calendar', '/projects/home/threads/t2'],
  ] as const) {
    await until(() => linkTo(title) !== undefined)
    // A browser puts the focus on the link that is clicked, and it leaves with the page.
    act(() => { linkTo(title)!.focus(); linkTo(title)!.click() })
    await until(() => a.path() === path)
    // The keyboard stands on the very request, not on the conversation's other one.
    await until(() => document.activeElement?.getAttribute('aria-label') === t.request)
    expect(document.activeElement!.textContent).toContain(title)
    act(() => window.history.back())
    await until(() => a.path() === '/today' && document.activeElement === linkTo(title))
  }
})

it.each([
  { person: english, wrote: 'Message to you in a group · Alpha · AYLUL', count: 'Needs you: 2', mark: 'Needs you', language: 'English' },
  { person: arabic, wrote: 'رسالة إليك في مجموعة · Alpha · AYLUL', count: 'يحتاج إليك: 2', mark: 'يحتاج إليك', language: 'Arabic' },
])('counts a message a group member wrote to the person, and opens its group, in $language', async t => {
  // The list of groups says nothing of it here: the one reading does.
  const group = { id: 'g1', name: 'Team', needs_you: false, created_at: 'now', members: [{ slug: 'alpha', name: 'Alpha', thread_id: 'm1' }] }
  const wrote = waits('message', 'Which of the two do you want?', { agent: 'Alpha', at: at({ group_id: 'g1', item_id: 'n1' }) })
  const a = await open(t.person, {
    'GET /api/groups': [group], 'GET /api/groups/g1': group, 'GET /api/groups/g1/messages': [],
    'GET /api/aylul/agents': { project_id: 'home', agents: [] }, 'GET /api/threads/m1/operations': [],
    'GET /api/standing': reading([stands(projectFixture, { waiting: [waits('question', 'Which store first?')] }), stands(hidden, { assistant: true, waiting: [wrote] })]),
  })
  await until(() => hrefOf('Which of the two do you want?') === '/aylul/groups/g1')
  expect(linkTo('Which of the two do you want?')!.textContent).toContain(t.wrote)
  expect(document.querySelector('#app-sidebar a[href="/today"] [role="img"]')!.getAttribute('aria-label')).toBe(t.count)
  act(() => linkTo('Which of the two do you want?')!.click())
  await until(() => a.path() === '/aylul/groups/g1')
  await until(() => document.querySelector('#app-sidebar a[href="/aylul/groups/g1"] [role="img"]')?.getAttribute('aria-label') === t.mark)
})

it('opens a group member’s request on the group’s page, with the keyboard on it', async () => {
  vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {})
  const group = { id: 'g1', name: 'Team', needs_you: true, created_at: 'now',
    members: [{ slug: 'alpha', name: 'Alpha', thread_id: 'm1' }, { slug: 'beta', name: 'Beta', thread_id: 'm2' }] }
  let down = false
  const a = await open(english, {
    'GET /api/groups': [group], 'GET /api/groups/g1': group, 'GET /api/groups/g1/messages': [],
    'GET /api/aylul/agents': { project_id: 'home', agents: [] },
    'GET /api/threads/m1/operations': [], 'GET /api/threads/m2/operations': [],
    'GET /api/threads/m2': { ...threadFixture, id: 'm2', project_id: 'home' },
    'GET /api/standing': reading([stands(hidden, { assistant: true, waiting: [asks('r1', 'm1', 'Read a file', 'alpha', 'g1'), asks('r2', 'm2', 'Run the tests', 'beta', 'g1')] })]),
    'GET /api/aylul/permissions': () => down ? fails('Requests are away.')()
      : Response.json([permission('r1', 'm1', 'Read a file', 'alpha'), permission('r2', 'm2', 'Run the tests', 'beta')]),
  })
  await until(() => hrefOf('Run the tests') === '/aylul/groups/g1#permission-r2')
  act(() => linkTo('Run the tests')!.click())
  await until(() => a.path() === '/aylul/groups/g1' && document.activeElement?.tagName === 'ARTICLE')
  expect(document.activeElement!.textContent).toContain('Run the tests')
  // A request drawn again after a failed read does not take the keyboard from someone writing.
  const box = page().querySelector('textarea')!
  act(() => box.focus())
  down = true
  await act(async () => { await invalidatePermissions(a.queryClient) })
  await until(() => said().includes('Requests are away.'))
  down = false
  await act(async () => { await invalidatePermissions(a.queryClient) })
  await until(() => said().includes('Run the tests'))
  expect(document.activeElement).toBe(box)
})
