// @vitest-environment happy-dom
import { ApiError } from '@/api/error'
import { savePersonAnswer } from '@/api/person'
import { speechQuery } from '@/api/speech'
import { I18nProvider } from '@/i18n'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, useEffect } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { sentences, spoken, withoutCode } from './clean-text'
import { stopSpeaking } from './speaker'
import { TalkStrip } from './talk-parts'
import { type Handover, type HeardReply, useTalk } from './use-talk'
import { VoiceError } from './voice-error'

const ear = vi.hoisted(() => ({ level: 0, recordings: 0, open: 0, refused: null as Error | null }))
vi.mock('./microphone', () => ({
  Microphone: {
    open: async () => {
      if (ear.refused !== null) throw ear.refused
      ear.open += 1
      let closed = false
      return {
        level: () => ear.level, record: () => { ear.recordings += 1 }, finish: async () => new Blob(['sound']), discard() {},
        close() { if (!closed) ear.open -= 1; closed = true },
      }
    },
  },
}))
/** The provider that writes sound down, asked and answered in memory. */
const provider = vi.hoisted(() => ({
  asked: [] as { audio: Blob; signal: AbortSignal | undefined }[],
  answer: (): Promise<string> => Promise.resolve(''),
}))
vi.mock('@/api/speech', async original => ({
  ...await original<typeof import('@/api/speech')>(),
  transcribe: (audio: Blob, signal?: AbortSignal) => { provider.asked.push({ audio, signal }); return provider.answer() },
}))

const said: string[] = []
/** Whether the system's voice finishes a sentence by itself. */
let finishes = false
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true)
  vi.useFakeTimers()
  finishes = false
  said.length = 0
  Object.assign(ear, { level: 0, open: 0, refused: null })
  provider.asked.length = 0
  provider.answer = () => Promise.resolve('')
  vi.stubGlobal('SpeechSynthesisUtterance', class {
    text: string
    constructor(text: string) { this.text = text }
  })
  vi.stubGlobal('speechSynthesis', {
    speak: (u: { text: string; onend?: () => void }) => { said.push(u.text); if (finishes) queueMicrotask(() => u.onend?.()) },
    cancel: () => {},
  })
})
let leave = async () => {}
afterEach(async () => {
  await leave()
  leave = async () => {}
  stopSpeaking()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

/** A conversation over the hook and its strip alone, whose words go to `send`. */
async function conversation(send: (words: string) => Handover = () => ({ kind: 'handled' }), language: 'en' | 'ar' = 'en') {
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } })
  await client.fetchQuery({ queryKey: speechQuery.queryKey, queryFn: () => ({ providers: [], listen: 'local', speak: null }) })
  await savePersonAnswer(client, { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null })
  const held: { talk?: ReturnType<typeof useTalk> } = {}
  const sent: string[] = []
  const kept: string[] = []
  function Host({ reply, running }: { reply: HeardReply; running: string | null }) {
    const talk = useTalk(reply, {
      running, send: words => { sent.push(words); return send(words) }, keep: words => { kept.push(words) },
    })
    useEffect(() => { held.talk = talk })
    return <TalkStrip phase={talk.phase} level={0} problem={talk.problem} onInterrupt={talk.interrupt} onEnd={talk.stop} />
  }
  const container = document.createElement('div')
  const root = createRoot(container)
  const show = (reply: HeardReply, running: string | null = reply.done ? null : reply.op) => act(async () => {
    root.render(<QueryClientProvider client={client}><I18nProvider><Host reply={reply} running={running} /></I18nProvider></QueryClientProvider>)
  })
  const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms) })
  await show({ op: null, text: '', done: true })
  leave = () => act(async () => root.unmount())
  const idle = vi.getTimerCount()
  await act(async () => held.talk!.start())
  return {
    /** The timers that run while no conversation is on. */
    idle,
    talk: () => held.talk!, strip: () => container.textContent, show, wait, sent, kept,
    end: () => act(async () => held.talk!.stop()),
    unmount: leave,
    /** The person speaks, then pauses. */
    speak: async () => {
      ear.level = 0.5
      await wait(300)
      ear.level = 0
      await wait(1500)
    },
  }
}

const lost = () => Promise.reject(new ApiError({ kind: 'unreachable' }, 'The daemon is not reachable'))
const failed = () => Promise.reject(new ApiError({ kind: 'daemon', status: 502, code: 'SPEECH_PROVIDER_FAILED' }, 'the provider is away'))
const unset = () => Promise.reject(new ApiError({ kind: 'daemon', status: 409, code: 'SPEECH_NOT_CONFIGURED' }, 'Add a key first'))
const words = (text: string) => () => Promise.resolve(text)

const accepted = (): Handover => ({ kind: 'accepted', delivery: Promise.resolve('delivered') })
const refused = (passing: boolean) => (): Handover => ({ kind: 'refused', passing })

/** Answers `answers` in turn, the last one from then on. */
function inTurn<T>(...answers: (() => T)[]) {
  return () => (answers.length > 1 ? answers.shift()! : answers[0]!)()
}

const SAYS = {
  en: {
    listening: 'Listening. Just speak.', writing: 'Writing down what you said…', sending: 'Sending what you said…', thinking: 'Thinking…',
    notSent: 'That could not be sent. Your words are in the message box.', unset: 'Add a key first',
    blocked: 'The microphone is blocked. Allow it for this page, then press again.',
  },
  ar: {
    listening: 'أستمع إليك، تفضّل بالكلام.', writing: 'جارٍ كتابة ما قلته…', sending: 'جارٍ إرسال ما قلته…', thinking: 'أفكّر…',
    notSent: 'تعذّر الإرسال. كلماتك في مربع الرسالة.', unset: 'Add a key first',
    blocked: 'الميكروفون محظور. اسمح به لهذه الصفحة ثم اضغط مرة أخرى.',
  },
}

it('reads words, not markup', () => {
  expect(spoken('## Plan\n- **Open** [the file](a/b.rs)\n```rust\nfn x() {}\n```\nSee https://x.y/z.')).toBe('Plan\nOpen the file\nSee link.')
  expect(sentences('Version 3.5 is out. Then', 0, false)).toEqual({ parts: ['Version 3.5 is out.'], next: 19 })
})

it('speaks a reply sentence by sentence and stops when the person speaks over it', async () => {
  const { talk, show, wait } = await conversation()
  await show({ op: 'a', text: 'One. Two is still', done: false })
  expect(said).toEqual(['One.'])
  expect(talk().phase).toBe('speaking')

  ear.level = 0.5
  await wait(400)
  expect(talk().phase).not.toBe('speaking')
  // The turn goes on, and nothing more of it is said.
  await show({ op: 'a', text: 'One. Two is still coming. Three.', done: true })
  expect(said).toEqual(['One.'])
})

describe('code in a reply', () => {
  const hidden = 'const a = 1. hidden.\n\nMore hidden. Still.'
  it.each([
    ['tildes', `~~~js\n${hidden}\n~~~`],
    ['tildes around backticks', `~~~\n${hidden}\n\`\`\`\nhidden too.\n\`\`\`\n~~~~`],
    ['backticks', `\`\`\`js\n${hidden}\n~~~\nhidden too.\n\`\`\``],
    ['a longer mark', `\`\`\`\`md\n${hidden}\n\`\`\`\nhidden too.\n\`\`\`\``],
    ['a list item', `1. A step.\n   ~~~\n   hidden. hidden.\n   ~~~`],
    ['a quote', `> ~~~\n> hidden. hidden.\n> ~~~`],
  ])('is never said while it streams, and what is around it is: %s', async (_name, code) => {
    finishes = true
    const text = `Before it.\n${code}\nAfter it, ~~not~~ code. Done.`
    for (const step of [1, 7]) {
      said.length = 0
      const { show, unmount } = await conversation()
      for (let to = step; to < text.length; to += step) await show({ op: 'a', text: text.slice(0, to), done: false })
      await show({ op: 'a', text, done: true })
      expect(said.filter(part => part !== 'A step.' && part !== '1.')).toEqual(['Before it.', 'After it, not code.', 'Done.'])
      await unmount()
    }
  })

  it('that is not closed yet, or was cut, stays unsaid', () => {
    expect(spoken('Look.\n~~~\nlet x. y.')).toBe('Look.')
    expect(withoutCode('a\n~~~\nb')).toBe('a\n   \n ')
  })

  it('ends with its fence, also where the next message of the turn follows at once', () => {
    expect(sentences(spoken('First.```js\nhidden.\n```Now the tests pass.'), 0, true).parts).toEqual(['First.', 'Now the tests pass.'])
    expect(spoken('First.\n~~~\nhidden.\n~~~js\nstill hidden.\n~~~\nThen.')).toBe('First.\nThen.')
  })

  it('leaves struck words and inline code alone', () => {
    expect(spoken('Use ~~the old~~ `new` one.\n~~all of it~~ gone.')).toBe('Use the old new one.\nall of it gone.')
  })
})

describe('sound that could not be written down at once', () => {
  it.each(['en', 'ar'] as const)('is tried again from memory, one try at a time, and sent once (%s)', async language => {
    provider.answer = inTurn(lost, failed, words('run the tests'))
    const { talk, strip, speak, wait, sent } = await conversation(accepted, language)
    await speak()
    expect(provider.asked).toHaveLength(1)
    expect(strip()).toContain(SAYS[language].writing)
    await wait(500)
    expect(provider.asked).toHaveLength(2)
    expect(sent).toEqual([])
    await wait(1500)
    expect(provider.asked).toHaveLength(3)
    expect(new Set(provider.asked.map(ask => ask.audio)).size).toBe(1)
    expect(sent).toEqual(['run the tests'])
    expect(talk().problem).toBeNull()
  })

  it('waits for a slow answer before it asks again', async () => {
    let lose = () => {}
    provider.answer = inTurn(() => new Promise<string>((_resolve, reject) => { lose = () => { lost().catch(reject) } }), words('hello'))
    const { speak, wait, sent } = await conversation(accepted)
    await speak()
    await wait(30_000)
    expect(provider.asked).toHaveLength(1)
    await act(async () => lose())
    await wait(500)
    expect(provider.asked).toHaveLength(2)
    expect(sent).toEqual(['hello'])
  })

  it.each(['en', 'ar'] as const)('is given up after a few tries, and the next words are heard (%s)', async language => {
    provider.answer = failed
    const { talk, strip, speak, wait, sent } = await conversation(accepted, language)
    await speak()
    await wait(60_000)
    expect(provider.asked).toHaveLength(4)
    expect(talk().phase).toBe('listening')
    expect(strip()).toContain(SAYS[language].listening)
    expect(strip()).toContain('the provider is away')
    provider.answer = words('again')
    await speak()
    expect(sent).toEqual(['again'])
    expect(talk().problem).toBeNull()
  })

  it('is not asked about again when the answer would be the same', async () => {
    provider.answer = unset
    const { talk, strip, speak, wait } = await conversation(accepted)
    await speak()
    await wait(60_000)
    expect(provider.asked).toHaveLength(1)
    expect(talk().phase).toBe('listening')
    expect(strip()).toContain(SAYS.en.unset)
  })
})

describe('words that are refused', () => {
  it.each(['en', 'ar'] as const)('are offered again until they are taken, then never again (%s)', async language => {
    provider.answer = words('run the tests')
    const { talk, strip, speak, wait, sent, kept } = await conversation(inTurn(refused(true), refused(true), accepted), language)
    await speak()
    expect(sent).toHaveLength(1)
    expect(strip()).toContain(SAYS[language].sending)
    await wait(250)
    expect(sent).toHaveLength(2)
    await wait(500)
    expect(sent).toHaveLength(3)
    expect(strip()).toContain(SAYS[language].thinking)
    await wait(2000)
    expect(sent).toHaveLength(3)
    expect(kept).toEqual([])
    expect(talk().problem).toBeNull()
  })

  it.each(['en', 'ar'] as const)('are kept once when nothing takes them, with the reason (%s)', async language => {
    provider.answer = words('run the tests')
    const { talk, strip, speak, wait, sent, kept } = await conversation(refused(true), language)
    await speak()
    await wait(60_000)
    expect(sent).toHaveLength(6)
    expect(kept).toEqual(['run the tests'])
    expect(talk().phase).toBe('listening')
    expect(strip()).toContain(SAYS[language].notSent)
  })

  it('for a reason that will not pass are kept at once', async () => {
    provider.answer = words('run the tests')
    const { talk, speak, sent, kept } = await conversation(refused(false))
    await speak()
    expect([sent, kept, talk().phase]).toEqual([['run the tests'], ['run the tests'], 'listening'])
  })
})

describe('ending the conversation', () => {
  const escape = () => act(async () => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })) })

  it.each(['End', 'Escape', 'leaving the page'])('while the words are being written down asks and sends nothing more: %s', async way => {
    let answer = (_text: string) => {}
    provider.answer = () => new Promise(resolve => { answer = resolve })
    const { speak, wait, sent, kept, end, unmount } = await conversation(accepted)
    await speak()
    await (way === 'End' ? end() : way === 'Escape' ? escape() : unmount())
    expect(provider.asked[0]!.signal!.aborted).toBe(true)
    expect(ear.open).toBe(0)
    await act(async () => answer('too late'))
    await wait(60_000)
    expect([provider.asked.length, sent, kept]).toEqual([1, [], []])
  })

  it('while a try waits for its moment leaves no try behind', async () => {
    provider.answer = lost
    const { idle, speak, wait, end } = await conversation(accepted)
    await speak()
    expect(vi.getTimerCount()).toBeGreaterThan(idle)
    await end()
    expect(vi.getTimerCount()).toBe(idle)
    await wait(60_000)
    expect(provider.asked).toHaveLength(1)
  })

  it.each(['End', 'Escape'])('while refused words wait keeps them for the person, unsent: %s', async way => {
    provider.answer = words('run the tests')
    const { speak, wait, sent, kept, end } = await conversation(refused(true))
    await speak()
    await (way === 'End' ? end() : escape())
    expect(kept).toEqual(['run the tests'])
    await wait(60_000)
    expect(sent).toHaveLength(1)
    expect(kept).toEqual(['run the tests'])
  })

  it('and starting again hears nothing from the one before', async () => {
    const answers: ((text: string) => void)[] = []
    provider.answer = () => new Promise(resolve => { answers.push(resolve) })
    const { talk, speak, sent, kept, end } = await conversation(accepted)
    await speak()
    await end()
    await act(async () => talk().start())
    await speak()
    expect(talk().phase).toBe('writing')
    await act(async () => answers[0]!('from before'))
    expect([talk().phase, sent, kept]).toEqual(['writing', [], []])
    await act(async () => answers[1]!('for this one'))
    expect(sent).toEqual(['for this one'])
  })

  it('a delivery that fails after it says nothing in the next conversation', async () => {
    let fail = () => {}
    provider.answer = words('run the tests')
    const { talk, speak, end } = await conversation(() => ({
      kind: 'accepted', delivery: new Promise(resolve => { fail = () => resolve('failed') }),
    }))
    await speak()
    expect(talk().phase).toBe('sending')
    await end()
    await act(async () => talk().start())
    await act(async () => fail())
    expect([talk().phase, talk().problem]).toEqual(['listening', null])
  })

  it('again and again leaves one microphone open, then none', async () => {
    const { idle, talk, end } = await conversation(accepted)
    for (let press = 0; press < 5; press += 1) {
      await act(async () => talk().stop())
      await act(async () => { talk().start(); talk().start() })
      expect(ear.open).toBe(1)
    }
    await end()
    expect(ear.open).toBe(0)
    expect(vi.getTimerCount()).toBe(idle)
  })
})

it.each(['en', 'ar'] as const)('says in the person\'s language why the microphone does not open (%s)', async language => {
  ear.refused = new VoiceError('microphoneBlocked')
  const { strip } = await conversation(accepted, language)
  expect(strip()).toContain(SAYS[language].blocked)
})
