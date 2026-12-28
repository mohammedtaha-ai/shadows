// Speech calls: the providers' settings, a recording to text, and text to audio.
import { queryOptions } from '@tanstack/react-query'
import { client, unwrap, unwrapEmpty } from './transport'
import type { components } from './schema'

export type Speech = components['schemas']['Speech']
export type SpeechProvider = components['schemas']['SpeechProvider']
export type SpeechProviderId = components['schemas']['SpeechProviderId']
export type SpeechProviderInput = components['schemas']['SpeechProviderInput']

export const speechQuery = queryOptions({
  queryKey: ['speech'], queryFn: () => unwrap(client.GET('/api/speech')),
})

export function saveSpeechProvider(id: SpeechProviderId, input: SpeechProviderInput) {
  return unwrap(client.PUT('/api/speech/providers/{id}', {
    params: { path: { id } }, body: { command_id: crypto.randomUUID(), ...input },
  }))
}
export function setSpeechKey(id: SpeechProviderId, value: string) {
  return unwrap(client.PUT('/api/speech/providers/{id}/key', {
    params: { path: { id } }, body: { command_id: crypto.randomUUID(), value },
  }))
}
export function removeSpeechKey(id: SpeechProviderId) {
  return unwrapEmpty(client.DELETE('/api/speech/providers/{id}/key', {
    params: { path: { id }, query: { command_id: crypto.randomUUID() } },
  }))
}
export function testSpeechProvider(id: SpeechProviderId) {
  return unwrap(client.POST('/api/speech/providers/{id}/test', { params: { path: { id } } }))
}
export function chooseSpeech(listen: SpeechProviderId | null, speak: string | null) {
  return unwrap(client.PUT('/api/speech/choice', {
    body: { command_id: crypto.randomUUID(), listen, speak },
  }))
}
export async function transcribe(audio: Blob, signal?: AbortSignal): Promise<string> {
  const body = new FormData()
  body.append('file', audio, 'speech')
  const answer = await unwrap(client.POST('/api/speech/transcribe', {
    body: { file: '' }, bodySerializer: () => body, signal,
  }))
  return answer.text
}
export function speak(text: string, provider: SpeechProviderId | null, signal?: AbortSignal): Promise<Blob> {
  return unwrap(client.POST('/api/speech/speak', {
    body: { text, provider }, parseAs: 'blob', signal,
  })) as Promise<Blob>
}

export type LiveVoice = components['schemas']['LiveVoice']

export function chooseLiveVoice(voice: string) {
  return unwrap(client.PUT('/api/speech/live/voice', { body: { command_id: crypto.randomUUID(), voice } }))
}
export function setLiveKey(value: string) {
  return unwrap(client.PUT('/api/speech/live/key', { body: { command_id: crypto.randomUUID(), value } }))
}
export function removeLiveKey() {
  return unwrapEmpty(client.DELETE('/api/speech/live/key', { params: { query: { command_id: crypto.randomUUID() } } }))
}
export function testLive() {
  return unwrap(client.POST('/api/speech/live/test', {}))
}
/** Opens a call in the conversation; the answer holds a pass for this one call. */
export function openLiveCall(threadId: string) {
  return unwrap(client.POST('/api/speech/live/calls', { body: { thread_id: threadId } }))
}
/** Keeps one utterance of a call in its conversation; it starts no turn. */
export function keepSpoken(threadId: string, commandId: string, by: components['schemas']['CallSpeaker'], text: string): Promise<void> {
  return unwrapEmpty(client.POST('/api/threads/{id}/spoken', {
    params: { path: { id: threadId } }, body: { command_id: commandId, by, text },
  }))
}
