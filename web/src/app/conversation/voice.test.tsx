// @vitest-environment happy-dom
//
// The message box's voice buttons, over a browser that has on-device speech and
// one that has not: nothing is offered that this device cannot do, and speaking
// never sends.

import { act } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { agentEntry } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, typeInto, until } from '@/test/test-app'
import { languageOf, spokenText } from './speech'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
  localStorage.clear()
  vi.unstubAllGlobals()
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

const box = () => document.querySelector<HTMLTextAreaElement>('textarea')
const mic = () => app!.button('Dictate on this device') ?? app!.button('Stop dictating')

describe('dictation', () => {
  it('writes what it hears into the box, on this device, and sends nothing', async () => {
    withRecognition('available')
    app = await startApp('/projects/p1/new', answers())
    await until(() => mic() !== undefined && !mic()!.disabled)
    expect(FakeRecognition.asked.every(asked => asked.processLocally)).toBe(true)
    typeInto(box()!, 'Plan')
    const providerMic = () => document.querySelector('[aria-label="Speak your message"]')
    expect(providerMic()).not.toBeNull()
    act(() => mic()!.click())
    expect(providerMic()).toBeNull()
    const recognition = FakeRecognition.last!
    expect(recognition).toMatchObject({ started: true, processLocally: true, interimResults: false })
    expect(mic()!.getAttribute('aria-pressed')).toBe('true')
    act(() => recognition.hear('not yet', false))
    act(() => recognition.hear(' the release '))
    expect(box()!.value).toBe('Plan the release')
    act(() => mic()!.click())
    expect(recognition.started).toBe(false)
    expect(providerMic()).not.toBeNull()
    expect(mic()!.getAttribute('aria-pressed')).toBe('false')
    expect(app.calls.filter(call => !call.startsWith('GET '))).toEqual([])
  })

  it.each(['downloadable', 'downloading', 'unavailable'])('offers no microphone when the language is %s', async (answer) => {
    withRecognition(answer)
    app = await startApp('/projects/p1/new', answers())
    await until(() => box() !== null && FakeRecognition.asked.length > 0)
    await act(async () => {})
    expect(mic()).toBeUndefined()
  })

  it('offers no microphone in a browser without on-device recognition', async () => {
    app = await startApp('/projects/p1/new', answers())
    await until(() => box() !== null)
    expect(mic()).toBeUndefined()
  })

  it('says when the microphone is blocked, and stops when the page is left', async () => {
    withRecognition('available')
    app = await startApp('/projects/p1/new', answers())
    await until(() => mic() !== undefined && !mic()!.disabled)
    act(() => mic()!.click())
    act(() => FakeRecognition.last!.fail('not-allowed'))
    expect(app.text()).toContain('The microphone is blocked.')
    act(() => mic()!.click())
    const second = FakeRecognition.last!
    expect(second.started).toBe(true)
    expect(app.text()).not.toContain('The microphone is blocked.')
    app.unmount()
    app = null
    expect(second.started).toBe(false)
  })
})

describe('reading replies aloud', () => {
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
    return async (body: string, shows: string) => {
      const entry = agentEntry(`a${entries.length + 1}`, body)
      entries.push(entry)
      await act(async () => source()!.durable(entries.length - 1, 'ThreadEntryAppended', 'op1', { ordinal: entry.ordinal, kind: entry.kind }))
      await until(() => app!.text().includes(shows))
    }
  }

  it('is not offered without a voice on this device', async () => {
    withVoices([{ lang: 'en-US', localService: false }])
    app = await startApp('/projects/p1/new', answers())
    await until(() => box() !== null)
    expect(app.button("Read replies aloud with this device's voice")).toBeUndefined()
    expect(app.button('Send')).toBeDefined()
  })

  it('reads only what lands after it is turned on, and stops when turned off', async () => {
    const speech = withVoices([{ lang: 'en-GB', localService: true }])
    const land = await conversation()
    await land('Silent answer', 'Silent answer')
    expect(speech.speak).not.toHaveBeenCalled()

    act(() => app!.button("Read replies aloud with this device's voice")!.click())
    expect(speech.speak).not.toHaveBeenCalled()
    await land('Spoken **answer**', 'Spoken answer')
    await until(() => speech.speak.mock.calls.length === 1)
    expect(speech.speak.mock.calls[0]![0]).toMatchObject({ text: 'Spoken answer', lang: 'en-GB' })

    speech.cancel.mockClear()
    act(() => app!.button('Stop reading replies aloud')!.click())
    expect(speech.cancel).toHaveBeenCalled()
  })

  it('says so when no voice here speaks the reply’s language', async () => {
    const speech = withVoices([{ lang: 'en-US', localService: true }])
    localStorage.setItem('shadows.read-replies', 'on')
    app = await startApp('/projects/p1/threads/t1', answers({ entries: [agentEntry('a1', 'مرحبا بك في المشروع')] }))
    await until(() => app!.text().includes("no voice for this reply's language"))
    expect(speech.speak).not.toHaveBeenCalled()
  })
})

it('reads words, not markup or code', () => {
  expect(spokenText('# Title\n\nSee [the plan](https://x.test) and `code`.\n\n```ts\nconst a = 1\n```\n- one\n- **two**\n\n| a | b |\n|---|---|')).toEqual([
    'Title', 'See the plan and code .', 'one', 'two', 'a b',
  ])
  expect(languageOf('شغّل cargo test الآن على المشروع')).toBe('ar')
  expect(languageOf('Run it now')).toBe('en')
})
