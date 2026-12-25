// @vitest-environment happy-dom
//
// Dictation and spoken replies in the message box: one control for each, which says where the voice
// goes before it is used. The microphone, the provider and the browser's own speech are stand-ins.

import { act } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ThreadEntry } from '@/api/threads'
import { agentEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { groq, localProvider, speechOf } from '@/test/speech-fixtures'
import { type Answer, type TestApp, startApp, typeInto, until } from '@/test/test-app'

const ear = vi.hoisted(() => ({ open: 0, opened: 0 }))
vi.mock('../voice/microphone', () => ({
  Microphone: {
    open: async () => {
      ear.open += 1
      ear.opened += 1
      return {
        level: () => 0, record() {}, discard() {}, finish: async () => new Blob(['sound'], { type: 'audio/webm' }),
        close() { ear.open -= 1 },
      }
    },
  },
}))

/** The provider that writes a recording down. */
const provider = vi.hoisted(() => ({ answer: async () => '' }))
vi.mock('@/api/speech', async original => ({
  ...await original<typeof import('@/api/speech')>(), transcribe: () => provider.answer(),
}))

let app: TestApp | null = null
beforeEach(() => Object.assign(ear, { open: 0, opened: 0 }))
afterEach(() => {
  app?.unmount()
  app = null
  localStorage.clear()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  delete (window as unknown as Record<string, unknown>).SpeechRecognition
  delete (window as unknown as Record<string, unknown>).speechSynthesis
})

class FakeRecognition extends EventTarget {
  static answer = 'available'
  static asked: { langs: string[]; processLocally: boolean }[] = []
  static last: FakeRecognition | null = null
  static available = async (options: { langs: string[]; processLocally: boolean }) => {
    FakeRecognition.asked.push(options)
    return FakeRecognition.answer
  }
  lang = ''
  continuous = false
  interimResults = true
  processLocally = false
  started = false
  constructor() { super(); FakeRecognition.last = this }
  start() { this.started = true }
  stop() { this.end() }
  abort() { this.end() }
  end() { this.started = false; this.dispatchEvent(new Event('end')) }
  hear(transcript: string, isFinal = true) {
    const result = Object.assign([{ transcript }], { isFinal })
    this.dispatchEvent(Object.assign(new Event('result'), { resultIndex: 0, results: [result] }))
  }
  fail(error: string) { this.dispatchEvent(Object.assign(new Event('error'), { error })); this.end() }
}

function withRecognition(answer: string) {
  FakeRecognition.answer = answer
  FakeRecognition.asked = []
  FakeRecognition.last = null
  Object.assign(window, { SpeechRecognition: FakeRecognition })
}

function withVoices(voices: { lang: string; localService: boolean }[]) {
  const speech = { getVoices: () => voices, speak: vi.fn(), cancel: vi.fn(), addEventListener() {}, removeEventListener() {} }
  Object.assign(window, { speechSynthesis: speech })
  vi.stubGlobal('SpeechSynthesisUtterance', class { voice: unknown; lang = ''; text: string; constructor(text: string) { this.text = text } })
  return speech
}

const box = () => document.querySelector<HTMLTextAreaElement>('textarea')!
const names = () => [...document.querySelectorAll('button')].map(button => button.getAttribute('aria-label') ?? '')
  .filter(name => /^(Dictate|Talk|Stop dictating)/.test(name))
const sends = () => app!.calls.filter(call => !call.startsWith('GET ') && !call.includes('/speech/'))
const press = (name: string) => act(async () => app!.button(name)!.click())

/** A new conversation's page once its voice controls know where a voice would go. */
async function draft(speech: Answer, table: Record<string, Answer> = {}) {
  app = await startApp('/projects/p1/new', { ...answers(), 'GET /api/speech': speech, ...table })
  await until(() => names().length > 0 && !document.querySelector('[title^="Finding out where"]'))
}

describe('where the voice goes', () => {
  it.each([
    ['a provider', speechOf(groq), ['Dictate through Groq', 'Talk through Groq']],
    ['a server on this machine', speechOf(localProvider), ['Dictate on this device', 'Talk on this device']],
    ['a server elsewhere', speechOf({ ...localProvider, base_url: 'https://voice.example.org/v1' }), ['Dictate through voice.example.org', 'Talk through voice.example.org']],
    ['two providers', speechOf(localProvider, groq), ['Dictate on this device', 'Talk through Groq']],
  ])('is said by the one control for each before it is used: %s', async (_name, speech, shown) => {
    await draft(speech)
    expect(names()).toEqual(shown)
  })

  it('is this device for dictation where the browser can, also beside a provider, until the person chooses', async () => {
    withRecognition('available')
    await draft(speechOf(groq))
    expect(names()).toEqual(['Dictate on this device', 'Talk through Groq'])
    expect(FakeRecognition.asked.every(asked => asked.processLocally)).toBe(true)
    app!.unmount()
    localStorage.setItem('shadows.voice', JSON.stringify({ dictateHere: false }))
    await draft(speechOf(groq))
    expect(names()).toEqual(['Dictate through Groq', 'Talk through Groq'])
  })

  it('outside this device is told and agreed to once, before the microphone opens', async () => {
    await draft(speechOf(groq))
    await press('Dictate through Groq')
    await until(() => app!.text().includes('Your voice goes to Groq'))
    expect(ear.opened).toBe(0)
    await press('Start dictating')
    await until(() => ear.open === 1)
    await press('Cancel')
    await press('Dictate through Groq')
    await until(() => ear.opened === 2)
  })

  it.each([['Groq hears', speechOf(groq)], ['Groq reads', speechOf(localProvider, groq)]])(
    'is asked about again for a talk, which sends each sentence on: %s', async (_name, speech) => {
      localStorage.setItem('shadows.voice', JSON.stringify({ agreed: [] }))
      await draft(speech)
      await press('Talk through Groq')
      await until(() => app!.button('Start talking') !== undefined)
      expect(app!.text()).toContain('after 3 seconds of quiet')
      expect(ear.opened).toBe(0)
    })

  it('that could not be read opens no microphone, and can be asked for again', async () => {
    let reads = 0
    await draft(() => ++reads === 1 ? new Response('no', { status: 500 }) : Response.json(speechOf(groq)))
    await press('Dictate')
    await until(() => app!.text().includes('It could not be found out where your voice would go'))
    expect(ear.opened).toBe(0)
    // The card stands last: the page behind it has a Retry of its own.
    await act(async () => app!.buttons('Retry').at(-1)!.click())
    await until(() => names().includes('Dictate through Groq'))
  })

  it('is nowhere yet: both say how to set it up', async () => {
    await draft(speechOf(null))
    for (const name of ['Dictate', 'Talk']) {
      await press(name)
      await until(() => app!.button('Set up voice') !== undefined)
      await press(name)
      await until(() => app!.button('Set up voice') === undefined)
    }
  })
})

describe('dictation on this device', () => {
  it('writes what it hears into the box and sends nothing', async () => {
    withRecognition('available')
    await draft(speechOf(null))
    typeInto(box(), 'Plan')
    await press('Dictate on this device')
    const recognition = FakeRecognition.last!
    expect(recognition).toMatchObject({ started: true, processLocally: true, interimResults: false })
    act(() => recognition.hear('not yet', false))
    act(() => { recognition.hear(' the '); recognition.hear('release') })
    expect(box().value).toBe('Plan the release')
    await press('Stop dictating')
    expect(recognition.started).toBe(false)
    expect(names()).toContain('Dictate on this device')
    expect(sends()).toEqual([])
    expect(app!.text()).not.toContain('No words were heard')
  })

  it.each(['downloadable', 'downloading', 'unavailable'])('is not offered when the language is %s', async (answer) => {
    withRecognition(answer)
    await draft(speechOf(null))
    expect(names()).toEqual(['Dictate', 'Talk'])
  })

  it('says when it stopped by itself, and keeps what was written', async () => {
    withRecognition('available')
    await draft(speechOf(null))
    await press('Dictate on this device')
    act(() => FakeRecognition.last!.hear('first half'))
    await act(async () => FakeRecognition.last!.end())
    expect(app!.text()).toContain('Dictation stopped.')
    expect(box().value).toBe('first half')
  })

  it('says when the microphone is blocked, and stops when the page is left', async () => {
    withRecognition('available')
    await draft(speechOf(null))
    await press('Dictate on this device')
    await act(async () => FakeRecognition.last!.fail('not-allowed'))
    expect(app!.text()).toContain('The microphone is blocked.')
    await press('Dictate on this device')
    const second = FakeRecognition.last!
    expect(second.started).toBe(true)
    expect(app!.text()).not.toContain('The microphone is blocked.')
    app!.unmount()
    app = null
    expect(second.started).toBe(false)
  })
})

describe('dictation through a provider', () => {
  const agreed = () => localStorage.setItem('shadows.voice', JSON.stringify({ agreed: ['hears groq'] }))

  it('keeps the recording when the provider fails, and writes it down when asked again', async () => {
    agreed()
    provider.answer = async () => {
      // The app's own copy: each start loads its modules afresh.
      const { ApiError } = await import('@/api/error')
      throw new ApiError({ kind: 'daemon', status: 409, code: 'SPEECH_NOT_CONFIGURED' }, 'The key was refused.')
    }
    await draft(speechOf(groq))
    typeInto(box(), 'Plan')
    await press('Dictate through Groq')
    await until(() => names().includes('Stop dictating'))
    await press('Stop dictating')
    await until(() => app!.text().includes('The recording is still here.'))
    expect(box().value).toBe('Plan')
    provider.answer = async () => 'the release'
    await press('Try again')
    await until(() => box().value === 'Plan the release')
    expect(ear.opened).toBe(1)
    expect(sends()).toEqual([])
  })

  it('records nothing while this device is offline', async () => {
    agreed()
    vi.spyOn(navigator, 'onLine', 'get').mockReturnValue(false)
    await draft(speechOf(groq))
    await press('Dictate through Groq')
    expect(app!.text()).toContain('This device is offline')
    expect(ear.opened).toBe(0)
  })
})

describe('reading replies aloud', () => {
  const on = () => localStorage.setItem('shadows.voice', JSON.stringify({ readReplies: true }))
  /** An open conversation; the answer lands one more reply in it. */
  async function conversation() {
    const entries = [agentEntry('a1', 'Earlier answer')]
    app = await startApp('/projects/p1/threads/t1', {
      ...answers(), 'GET /api/threads/t1/entries': () => Response.json(entries),
    })
    await until(() => app!.text().includes('Earlier answer'))
    const source = () => app!.sources.find(stream => stream.param('thread_id') === 't1')
    await until(() => source() !== undefined)
    await act(async () => source()!.caughtUp(0))
    return async (body: string, shows: string, card: ThreadEntry['card'] = null) => {
      const entry = { ...agentEntry(`a${entries.length + 1}`, body), card }
      entries.push(entry)
      await act(async () => source()!.durable(entries.length - 1, 'ThreadEntryAppended', 'op1', { ordinal: entry.ordinal, kind: entry.kind }))
      await until(() => app!.text().includes(shows))
    }
  }

  it('reads what lands with this device’s voice, and the reply’s own button stops it', async () => {
    on()
    const speech = withVoices([{ lang: 'en-GB', localService: true }])
    const land = await conversation()
    expect(speech.speak).not.toHaveBeenCalled()
    await land('Spoken **answer**', 'Spoken answer')
    await until(() => speech.speak.mock.calls.length === 1)
    expect(speech.speak.mock.calls[0]![0]).toMatchObject({ text: 'Spoken answer', lang: 'en-GB' })
    speech.cancel.mockClear()
    await press('Stop reading')
    expect(speech.cancel).toHaveBeenCalled()
  })

  it('says of a reply that was cut that it was, to a person who does not see the mark', async () => {
    on()
    const speech = withVoices([{ lang: 'en-GB', localService: true }])
    const land = await conversation()
    const heard: string[] = []
    speech.speak.mockImplementation((said: SpeechSynthesisUtterance) => { heard.push(said.text); setTimeout(() => said.onend?.({} as SpeechSynthesisEvent), 0) })
    await land('Half of an answer', 'Half of an answer', { cut_at: '2026-12-25T10:00:00Z' })
    await until(() => heard.join(' ').includes('cut here'))
    expect(heard[0]).toBe('Half of an answer')
  })

  it('reads nothing until the person asks for it', async () => {
    const speech = withVoices([{ lang: 'en-GB', localService: true }])
    const land = await conversation()
    await land('Silent answer', 'Silent answer')
    await act(async () => {})
    expect(speech.speak).not.toHaveBeenCalled()
  })

  it('never gives a reply to a voice that is not on this device, and says what is missing', async () => {
    on()
    const speech = withVoices([{ lang: 'en-US', localService: true }, { lang: 'ar-SA', localService: false }])
    const land = await conversation()
    await land('مرحبا بك في المشروع', 'مرحبا')
    await until(() => app!.text().includes('This device has no Arabic voice'))
    expect(speech.speak).not.toHaveBeenCalled()
  })
})
