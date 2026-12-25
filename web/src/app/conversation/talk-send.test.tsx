// @vitest-environment happy-dom
//
// What is said while talking reaches the conversation once, or waits in the message box; what is
// typed there is the person's and stays. The microphone, the provider that writes the words down
// and the device's voice are stand-ins: no sound is recorded and no provider is asked.

import { act } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Person } from '@/api/person'
import { fakeChoices, runningOperation, threadFixture } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { loadTestRouter } from '@/test/load-router'
import { localProvider, speechOf } from '@/test/speech-fixtures'
import { type TestApp, choose, startApp, typeInto, until } from '@/test/test-app'

const ear = vi.hoisted(() => ({ level: 0, words: [] as string[] }))
const carried = vi.hoisted(() => ({
  upload: (): Promise<never> => Promise.reject(new Error('no upload in this test')),
  marks: [] as unknown[],
}))
vi.mock('../voice/microphone', () => ({
  Microphone: {
    open: async () => ({
      level: () => ear.level, record() {}, finish: async () => new Blob(['sound'], { type: 'audio/webm' }), discard() {}, close() {},
    }),
  },
}))
vi.mock('@/api/speech', async original => ({
  ...await original<typeof import('@/api/speech')>(),
  transcribe: async () => ear.words.shift() ?? '',
}))
vi.mock('@/api/threads', async original => ({
  ...await original<typeof import('@/api/threads')>(),
  uploadAttachment: () => carried.upload(),
}))
vi.mock('@/app/page-marks', async original => ({
  ...await original<typeof import('@/app/page-marks')>(),
  usePageMarks: () => carried.marks,
  prepareMarks: () => Promise.reject(new Error('the page went away')),
}))

const said: string[] = []
let open: TestApp | null = null
beforeEach(() => {
  // Only the ear's tick and its clock are moved by hand; the app's own waits run as they do.
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'performance'] })
  ear.level = 0
  ear.words = []
  carried.marks = []
  said.length = 0
  Object.assign(window, {
    speechSynthesis: {
      getVoices: () => [{ lang: 'en-GB', localService: true }], addEventListener() {}, removeEventListener() {}, cancel() {},
      speak(utterance: SpeechSynthesisUtterance) { said.push(utterance.text); setTimeout(() => utterance.onend?.({} as SpeechSynthesisEvent), 0) },
    },
  })
  vi.stubGlobal('SpeechSynthesisUtterance', class { text: string; constructor(text: string) { this.text = text } })
})
afterEach(() => {
  open?.unmount()
  open = null
  vi.useRealTimers()
  vi.unstubAllGlobals()
  delete (window as unknown as Record<string, unknown>).speechSynthesis
  localStorage.clear()
})

const person: Person = { name: null, aylul_calls_me: null, language: 'en', theme: 'system', updated_at: null }
const WORDS = {
  en: { talk: 'Talk on this device', end: 'End', strip: 'Voice conversation', listening: 'Listening. Just speak.', notSent: 'That could not be sent. Your words are in the message box.', noAnswer: 'The turn ended with nothing to read aloud.', send: 'Send' },
  ar: { talk: 'تحدّث على هذا الجهاز', end: 'إنهاء', strip: 'محادثة صوتية', listening: 'أستمع إليك، تفضّل بالكلام.', notSent: 'تعذّر الإرسال. كلماتك في مربع الرسالة.', noAnswer: 'انتهى الدور دون ردّ يُقرأ.', send: 'إرسال' },
}

const speech = speechOf(localProvider)
const refused = () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'database is locked' }, { status: 500 })
const accepted = () => Response.json({ operation_id: 'op1' }, { status: 202 })

interface Sent { path: string; command_id: string; text: string }

/** The open conversation with the person already talking, and each message Core was given. */
async function talking(table: ReturnType<typeof answers> = answers(), language: 'en' | 'ar' = 'en') {
  const sent: Sent[] = []
  const recorded = (path: string) => {
    const answer = table[`POST ${path}`]
    return async (request: Request) => {
      const body = await request.clone().json() as { command_id: string; prompt?: string; text?: string }
      sent.push({ path, command_id: body.command_id, text: (body.prompt ?? body.text)! })
      return typeof answer === 'function' ? await (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
    }
  }
  const words = WORDS[language]
  const app = open = await startApp('/projects/p1/threads/t1', {
    ...table,
    'GET /api/speech': speech,
    'GET /api/me': { ...person, language },
    'POST /api/threads/t1/turns': recorded('/api/threads/t1/turns'),
    'POST /api/threads/t1/queue': recorded('/api/threads/t1/queue'),
  }, { ...person, language })
  await until(() => app.button(words.talk) !== undefined && app.button('fake-large') !== undefined)
  await until(() => app.calls.includes('GET /api/threads/t1/operations') && app.calls.includes('GET /api/speech'))
  await until(() => app.sources.some(source => source.param('thread_id') === 't1'))
  const stream = app.sources.find(source => source.param('thread_id') === 't1')!
  await act(async () => stream.caughtUp(0))
  await act(async () => app.button(words.talk)!.click())
  const strip = () => document.querySelector(`[aria-label="${words.strip}"]`)?.textContent ?? ''
  const listening = () => until(() => strip().includes(words.listening))
  await listening()
  return {
    app, sent, stream, strip, listening, words,
    box: () => app.container.querySelector('textarea')!,
    speak,
  }
}

/** The person speaks `text` and is then quiet for as long as ends it. */
async function speak(text: string) {
  ear.words.push(text)
  ear.level = 0.5
  await act(async () => { vi.advanceTimersByTime(60 * 5) })
  ear.level = 0
  await act(async () => { vi.advanceTimersByTime(60 * 55) })
}

/** An answer the test lets go when it chooses. */
function held() {
  const waiting: ((response: Response) => void)[] = []
  return {
    answer: () => new Promise<Response>(resolve => { waiting.push(resolve) }),
    asked: () => waiting.length,
    release: (response: Response, at = 0) => act(async () => waiting[at]!(response)),
  }
}

describe('a spoken message that Core refuses', () => {
  it.each(['en', 'ar'] as const)('goes back to listening, says why and keeps the words once (%s)', async language => {
    const talk = await talking(answers({ start: refused }), language)
    const text = language === 'ar' ? 'شغّل الاختبارات' : 'run the tests'
    await talk.speak(text)
    await until(() => talk.sent.length === 1)
    await until(() => talk.strip().includes(talk.words.notSent))
    expect(talk.strip()).toContain(talk.words.listening)
    expect(talk.box().value).toBe(text)

    await talk.speak(text)
    await until(() => talk.sent.length === 2)
    await until(() => talk.strip().includes(talk.words.notSent))
    expect(talk.box().value).toBe(text)
  })

  it('is the same command when it is sent from the box unchanged, and leaves the box once it is taken', async () => {
    let failing = true
    const talk = await talking(answers({ start: () => failing ? refused() : accepted() }))
    await talk.speak('run the tests')
    await until(() => talk.box().value === 'run the tests')
    failing = false
    await until(() => talk.app.button('Send')?.disabled === false)
    await act(async () => talk.app.button('Send')!.click())
    await until(() => talk.box().value === '')
    expect(talk.sent.map(message => message.text)).toEqual(['run the tests', 'run the tests'])
    expect(talk.sent[1]!.command_id).toBe(talk.sent[0]!.command_id)
  })

  it('said again and taken, leaves the box with only what is typed', async () => {
    let failing = true
    const talk = await talking(answers({ start: () => failing ? refused() : accepted() }))
    typeInto(talk.box(), 'my draft')
    await talk.speak('run the tests')
    await until(() => talk.box().value === 'my draft run the tests')
    failing = false
    await talk.speak('run the tests')
    await until(() => talk.box().value === 'my draft')
    expect(talk.sent[1]!.command_id).toBe(talk.sent[0]!.command_id)
  })

  it('does not hang when the message was to wait behind a running turn', async () => {
    const table = answers({ operations: [runningOperation()] })
    table['POST /api/threads/t1/queue'] = refused
    const talk = await talking(table)
    await talk.speak('then lint it')
    await until(() => talk.strip().includes(talk.words.notSent))
    expect(talk.strip()).toContain(talk.words.listening)
    expect(talk.box().value).toBe('then lint it')
    expect(talk.sent.map(message => message.path)).toEqual(['/api/threads/t1/queue'])
  })
})

describe('what is typed in the box', () => {
  it('stays when a spoken message is taken, and the spoken words do not join it', async () => {
    const talk = await talking()
    typeInto(talk.box(), 'my draft')
    await talk.speak('run the tests')
    await until(() => talk.app.button('Stop') !== undefined)
    expect(talk.sent.map(message => message.text)).toEqual(['run the tests'])
    expect(talk.box().value).toBe('my draft')
  })

  it.each([['taken', accepted, 'typed meanwhile'], ['refused', refused, 'typed meanwhile run the tests']] as const)(
    'can be written while a spoken message is on its way, which is then %s', async (_outcome, response, left) => {
      const start = held()
      const talk = await talking(answers({ start: start.answer }))
      await talk.speak('run the tests')
      await until(() => start.asked() === 1)
      expect(talk.box().readOnly).toBe(false)
      typeInto(talk.box(), 'typed meanwhile')
      await start.release(response())
      await until(() => talk.box().value === left)
      await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
      expect(talk.box().value).toBe(left)
      expect(talk.sent).toHaveLength(1)
    })

  it('is its own message: words said while it is sent by hand wait and follow as another', async () => {
    const start = held()
    const table = answers({ start: start.answer })
    table['POST /api/threads/t1/queue'] = () => Response.json({ status: 'waiting', message: {
      id: 'q1', thread_id: 't1', position: 1, prompt: 'by voice', model: 'fake-large', mode: 'acceptEdits', effort: 'high',
      focus: null, plan: null, last_error: null, created_at: 'x',
    } }, { status: 202 })
    const talk = await talking(table)
    typeInto(talk.box(), 'by hand')
    await until(() => talk.app.button('Send')?.disabled === false)
    await act(async () => talk.app.button('Send')!.click())
    await until(() => start.asked() === 1)
    await talk.speak('by voice')
    expect(talk.sent).toHaveLength(1)
    await start.release(accepted())
    await until(() => talk.sent.length === 2)
    await until(() => talk.strip().includes('What you said waits its turn'))
    expect(talk.sent.map(message => [message.path, message.text])).toEqual([
      ['/api/threads/t1/turns', 'by hand'], ['/api/threads/t1/queue', 'by voice'],
    ])
    expect(talk.sent[1]!.command_id).not.toBe(talk.sent[0]!.command_id)
    expect(talk.box().value).toBe('')
  })

  it('and a spoken message never share a command', async () => {
    let failing = true
    const talk = await talking(answers({ start: () => failing ? refused() : accepted() }))
    typeInto(talk.box(), 'by hand')
    await until(() => talk.app.button('Send')?.disabled === false)
    await act(async () => talk.app.button('Send')!.click())
    await until(() => talk.app.text().includes('database is locked'))
    await talk.speak('by voice')
    await until(() => talk.box().value === 'by hand by voice')
    failing = false
    await talk.speak('by voice')
    await until(() => talk.box().value === 'by hand')
    const [hand, voice, again] = talk.sent
    expect(voice!.command_id).not.toBe(hand!.command_id)
    expect(again!.command_id).toBe(voice!.command_id)
  })
})

describe('words that bring no reply', () => {
  it('a session command is acted on, and the draft and the ear stay as they were', async () => {
    const talk = await talking()
    typeInto(talk.box(), 'my draft')
    await talk.speak('/effort low')
    await until(() => talk.app.calls.includes('PUT /api/threads/t1/session/effort'))
    await talk.listening()
    expect(talk.box().value).toBe('my draft')
    expect(talk.strip()).not.toContain(talk.words.notSent)
    expect(talk.sent).toEqual([])
  })

  it.each(['en', 'ar'] as const)('a turn that ends without a word is not waited for (%s)', async language => {
    const talk = await talking(answers({ entries: [] }), language)
    await talk.speak('run the tests')
    await until(() => talk.sent.length === 1)
    await until(() => !talk.strip().includes(talk.words.listening))
    await act(async () => talk.stream.durable(9, 'OperationFailed', 'op1', { status_kind: 'Failed', cancel_requested: false }))
    await until(() => talk.strip().includes(talk.words.noAnswer))
    expect(talk.strip()).toContain(talk.words.listening)
    expect(talk.box().value).toBe('')
  })
})

describe('words the message box cannot take yet', () => {
  it('are sent once, as soon as the session is ready', async () => {
    let opened = () => {}
    const opening = new Promise<void>(resolve => { opened = resolve })
    const table = answers()
    let changed = false
    table['PUT /api/threads/t1/session/model'] = async () => {
      changed = true
      await opening
      return Response.json({ ...fakeChoices, current: { ...fakeChoices.current, model: 'fake-small' } })
    }
    const talk = await talking(table)
    await choose(talk.app, 'fake-large', 'fake-small')
    await until(() => changed)
    await talk.speak('run the tests')
    expect(talk.sent).toEqual([])
    await act(async () => opened())
    await until(() => talk.sent.length === 1)
    await until(() => talk.app.button('Stop') !== undefined)
    expect(talk.sent.map(message => message.text)).toEqual(['run the tests'])
    expect(talk.box().value).toBe('')
  })

  it('go to the box, never sent, when the person ends the conversation first', async () => {
    const start = held()
    const talk = await talking(answers({ start: start.answer }))
    typeInto(talk.box(), 'by hand')
    await until(() => talk.app.button('Send')?.disabled === false)
    await act(async () => talk.app.button('Send')!.click())
    await until(() => start.asked() === 1)
    await talk.speak('by voice')
    await act(async () => talk.app.button(talk.words.end)!.click())
    await start.release(accepted())
    await until(() => talk.box().value === 'by voice')
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 700)) })
    expect(talk.sent.map(message => message.text)).toEqual(['by hand'])
    expect(talk.box().value).toBe('by voice')
  })
})

describe('leaving the conversation', () => {
  const second = {
    'GET /api/projects/p1/threads': [threadFixture, { ...threadFixture, id: 't2', title: 'Second conversation' }],
    'POST /api/threads/t2/session': fakeChoices,
    'GET /api/threads/t2/entries': [], 'GET /api/threads/t2/operations': [], 'GET /api/threads/t2/queue': [],
  }
  /** To the other conversation and back; answers what its box held. */
  const awayAndBack = async (talk: Awaited<ReturnType<typeof talking>>, away = async () => {}) => {
    const router = await loadTestRouter()
    const go = async (id: string) => {
      await act(async () => { await router.navigate({ href: `/projects/p1/threads/${id}` }) })
      await until(() => talk.app.path().endsWith(id) && talk.box() !== null && talk.app.button('fake-large') !== undefined)
    }
    await go('t2')
    await away()
    const other = talk.box().value
    await go('t1')
    return other
  }

  it.each(['en', 'ar'] as const)('keeps the words that came back with what is typed there, for it alone and as the same command (%s)', async language => {
    let failing = true
    const talk = await talking({ ...answers({ start: () => failing ? refused() : accepted() }), ...second }, language)
    const [typed, text] = language === 'ar' ? ['مسودتي', 'شغّل الاختبارات'] : ['my draft', 'run the tests']
    typeInto(talk.box(), typed!)
    await talk.speak(text!)
    await until(() => talk.box().value === `${typed} ${text}`)
    expect(await awayAndBack(talk)).toBe('')
    expect(talk.box().value).toBe(`${typed} ${text}`)

    failing = false
    await until(() => talk.app.button(talk.words.talk) !== undefined)
    await act(async () => talk.app.button(talk.words.talk)!.click())
    await talk.listening()
    await talk.speak(text!)
    await until(() => talk.box().value === typed)
    expect(talk.sent.map(message => message.text)).toEqual([text, text])
    expect(talk.sent[1]!.command_id).toBe(talk.sent[0]!.command_id)
  })

  it('keeps words whose sending fails only after the person left', async () => {
    const start = held()
    const talk = await talking({ ...answers({ start: start.answer }), ...second })
    await talk.speak('run the tests')
    await until(() => start.asked() === 1)
    expect(await awayAndBack(talk, () => start.release(refused()))).toBe('')
    await until(() => talk.box().value === 'run the tests')
    expect(talk.sent).toHaveLength(1)
  })

  it('keeps words the box had not taken yet, and never sends them by itself', async () => {
    const start = held()
    const talk = await talking({ ...answers({ start: start.answer }), ...second })
    typeInto(talk.box(), 'by hand')
    await until(() => talk.app.button('Send')?.disabled === false)
    await act(async () => talk.app.button('Send')!.click())
    await until(() => start.asked() === 1)
    await talk.speak('by voice')
    await until(() => !talk.strip().includes(talk.words.listening))
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
    expect(await awayAndBack(talk, () => start.release(accepted()))).toBe('')
    await until(() => talk.box().value === 'by voice')
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 700)) })
    expect(talk.box().value).toBe('by voice')
    expect(talk.sent.map(message => message.text)).toEqual(['by hand'])
  })
})

describe('a talk that begins with the conversation', () => {
  const strip = () => document.querySelector('[aria-label="Voice conversation"]')?.textContent ?? ''
  const box = () => document.querySelector<HTMLTextAreaElement>('main textarea')!
  /** A new conversation's page, the person talking on it. */
  async function start(table: ReturnType<typeof answers> = {}) {
    const app = open = await startApp('/projects/p1/new', {
      ...answers(), 'POST /api/projects/p1/threads': () => Response.json(threadFixture, { status: 201 }), ...table, 'GET /api/speech': speech,
    })
    await until(() => app.button('Talk on this device') !== undefined && app.button('Send') !== undefined)
    await act(async () => app.button('Talk on this device')!.click())
    await until(() => strip().includes('Listening. Just speak.'))
    return app
  }

  it('makes it with its first words, goes on there and reads the reply; what is typed comes along unsent', async () => {
    const app = await start(answers({ operations: [runningOperation()] }))
    typeInto(box(), 'half a thought')
    await speak('begin with the tests')
    await until(() => app.path() === '/projects/p1/threads/t1')
    await until(() => strip().includes('Thinking'))
    expect(app.bodies).toContainEqual(expect.objectContaining({ prompt: 'begin with the tests' }))
    expect(app.bodies.filter(body => JSON.stringify(body).includes('half a thought'))).toEqual([])
    await until(() => box()?.value === 'half a thought')
    await until(() => app.sources.some(source => source.param('thread_id') === 't1'))
    const stream = app.sources.find(source => source.param('thread_id') === 't1')!
    await act(async () => stream.caughtUp(0))
    await act(async () => stream.emit('delta', JSON.stringify({ op: 'op1', text: 'On it. ' })))
    await until(() => said.includes('On it.'))
  })

  it('that made no conversation leaves the words in the box and listens on', async () => {
    const app = await start({ 'POST /api/projects/p1/threads': refused })
    typeInto(box(), 'half a thought')
    await speak('begin with the tests')
    await until(() => strip().includes('That could not be sent.'))
    expect(box().value).toBe('half a thought begin with the tests')
    expect(strip()).toContain('Listening. Just speak.')
    expect(app.path()).toBe('/projects/p1/new')
  })

  it('whose first turn fails goes on in the conversation, with the words in its box once', async () => {
    const app = await start({ 'POST /api/threads/t1/turns': refused })
    await speak('begin with the tests')
    await until(() => app.path() === '/projects/p1/threads/t1' && box() !== null)
    await until(() => strip().includes('That could not be sent.'))
    expect(box().value).toBe('begin with the tests')
    const router = await loadTestRouter()
    await act(async () => { await router.navigate({ href: '/projects/p1/new' }) })
    await until(() => app.path().endsWith('/new') && box() !== null)
    expect(box().value).toBe('')
  })

  it('and is left while its words could not be sent keeps them in the draft', async () => {
    const made = held()
    const app = await start({ 'POST /api/projects/p1/threads': made.answer })
    await speak('begin with the tests')
    await until(() => made.asked() === 1)
    const router = await loadTestRouter()
    await act(async () => { await router.navigate({ href: '/projects/p1/threads/t1' }) })
    await until(() => app.path().endsWith('/t1'))
    await made.release(refused())
    await act(async () => { await router.navigate({ href: '/projects/p1/new' }) })
    await until(() => app.path().endsWith('/new') && box()?.value === 'begin with the tests')
  })
})

describe('what goes with the words', () => {
  it('a picture that cannot be uploaded does not leave the person waiting', async () => {
    let fail = (_error: Error) => {}
    carried.upload = () => new Promise((_resolve, reject) => { fail = reject })
    const talk = await talking()
    vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:fixture-preview')
    vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {})
    const paste = new Event('paste', { bubbles: true, cancelable: true })
    Object.defineProperty(paste, 'clipboardData', { value: { files: [new File(['bytes'], 'a.png', { type: 'image/png' })], types: ['Files'] } })
    act(() => { talk.box().dispatchEvent(paste) })
    await until(() => document.querySelector('img[src="blob:fixture-preview"]') !== null)
    await talk.speak('what is this')
    expect(talk.strip()).not.toContain(talk.words.listening)
    await act(async () => fail(new Error('the disk is full')))
    await until(() => talk.strip().includes(talk.words.notSent))
    expect(talk.strip()).toContain(talk.words.listening)
    expect(talk.box().value).toBe('what is this')
    expect(talk.sent).toEqual([])
  })

  it('marks of a page that went away do not either', async () => {
    carried.marks = [{ id: 'm1' }]
    const talk = await talking()
    await talk.speak('move this up')
    await until(() => talk.strip().includes(talk.words.notSent))
    expect(talk.strip()).toContain(talk.words.listening)
    expect(talk.app.text()).toContain('the page went away')
    expect(talk.box().value).toBe('move this up')
    expect(talk.sent).toEqual([])
  })
})
