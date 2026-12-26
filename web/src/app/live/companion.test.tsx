// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { LiveCallView, LiveRequest } from '@/desktop'
import { useCompanionCall } from './companion'

const native = vi.hoisted(() => ({
  press: (_request: LiveRequest) => {}, shown: [] as (LiveCallView | null)[],
  binding: { agent: 'nour' as string | null, target: null as { threadId: string } | null, generation: 4 },
  targeted: [] as unknown[],
}))
vi.mock('@/desktop', () => ({
  isDesktop: () => true, tabId: () => 'tab', noteCompanionSend: async () => {},
  companionBinding: async () => native.binding,
  targetCompanionThread: async (...args: unknown[]) => { native.targeted.push(args) },
  onLiveRequest: (receive: (request: LiveRequest) => void) => { native.press = receive; return () => {} },
  showMain: async () => {},
  shareLiveCall: async (call: LiveCallView | null) => { native.shown.push(call) },
}))
vi.mock('@/api/aylul-profiles', () => ({
  agentsQuery: { queryKey: ['agents'], queryFn: async () => ({ project_id: 'home', agents: [] }) },
  agentThreadsQuery: () => ({ queryKey: ['threads'] }),
}))
vi.mock('@/api/threads', () => ({
  createThread: async (project: string, body: { profile: string }) => ({ id: `${project}-${body.profile}` }),
  getThread: async () => ({ project_id: 'home', profile: 'nour' }),
}))
vi.mock('@/api/speech', () => ({ openLiveCall: async () => { throw new Error('Talking live needs a Gemini key.') } }))
vi.mock('@/app/voice', () => ({ stopSpeaking: () => {}, endListening: () => {}, spoken: (text: string) => text }))
vi.mock('./sound', () => ({ Sound: { open: async () => ({ close() {}, level: () => 0, speaking: false }) } }))

let root: ReturnType<typeof createRoot>
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true)
  native.shown = []
  function Host() { useCompanionCall(); return null }
  root = createRoot(document.createElement('div'))
  await act(async () => root.render(<QueryClientProvider client={new QueryClient()}><Host /></QueryClientProvider>))
})
afterEach(() => { native.press('end'); act(() => root.unmount()); vi.unstubAllGlobals() })

it('opens a conversation with her agent and shows her why a call failed', async () => {
  native.press('start')
  await vi.waitFor(() => expect(native.shown.at(-1)?.phase).toBe('ended'))
  expect(native.targeted).toEqual([['home-nour', 4]])
  expect(native.shown[0]?.phase).toBe('calling')
  expect(native.shown.at(-1)?.problem).toContain('Gemini key')
  native.press('end')
  expect(native.shown.at(-1)).toBeNull()
})

it('says to choose an agent when she has none', async () => {
  native.binding = { agent: null, target: null, generation: 5 }
  native.press('start')
  await vi.waitFor(() => expect(native.shown.at(-1)?.problem).toContain('Choose an agent'))
})
