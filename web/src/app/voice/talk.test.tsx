// @vitest-environment happy-dom
import { speechQuery } from '@/api/speech'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, useEffect } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { sentences, spoken } from './clean-text'
import { stopSpeaking } from './speaker'
import { type HeardReply, useTalk } from './use-talk'

const ear = vi.hoisted(() => ({ level: 0, recordings: 0 }))
vi.mock('./microphone', () => ({
  Microphone: {
    open: async () => ({
      level: () => ear.level, record: () => { ear.recordings += 1 }, finish: async () => new Blob(), discard() {}, close() {},
    }),
  },
}))

const said: string[] = []
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true)
  vi.useFakeTimers()
  // The system's voice, which never finishes by itself here.
  vi.stubGlobal('SpeechSynthesisUtterance', class {
    text: string
    constructor(text: string) { this.text = text }
  })
  vi.stubGlobal('speechSynthesis', { speak: (u: { text: string }) => said.push(u.text), cancel: () => {} })
})
afterEach(() => { stopSpeaking(); vi.useRealTimers(); vi.unstubAllGlobals() })

it('reads words, not markup', () => {
  expect(spoken('## Plan\n- **Open** [the file](a/b.rs)\n```rust\nfn x() {}\n```\nSee https://x.y/z.')).toBe('Plan\nOpen the file\nSee link.')
  expect(sentences('Version 3.5 is out. Then', 0, false)).toEqual({ parts: ['Version 3.5 is out.'], next: 19 })
})

it('speaks a reply sentence by sentence and stops when the person speaks over it', async () => {
  const client = new QueryClient()
  await client.fetchQuery({ queryKey: speechQuery.queryKey, queryFn: () => ({ providers: [], listen: 'local', speak: null }) })
  const held: { talk?: ReturnType<typeof useTalk> } = {}
  function Host({ reply }: { reply: HeardReply }) {
    const talk = useTalk(reply, () => true)
    useEffect(() => { held.talk = talk })
    return null
  }
  const root = createRoot(document.createElement('div'))
  const show = (reply: HeardReply) => act(async () => {
    root.render(<QueryClientProvider client={client}><Host reply={reply} /></QueryClientProvider>)
  })
  await show({ op: null, text: '', done: true })
  await act(async () => held.talk!.start())
  await show({ op: 'a', text: 'One. Two is still', done: false })
  expect(said).toEqual(['One.'])
  expect(held.talk!.phase).toBe('speaking')

  ear.level = 0.5
  await act(async () => vi.advanceTimersByTimeAsync(400))
  expect(held.talk!.phase).not.toBe('speaking')
  // The turn goes on, and nothing more of it is said.
  await show({ op: 'a', text: 'One. Two is still coming. Three.', done: true })
  expect(said).toEqual(['One.'])
  act(() => root.unmount())
})
