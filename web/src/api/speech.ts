// Speech calls: the providers' settings, a recording to text, and text to audio.
import { queryOptions } from '@tanstack/react-query'
import { client, unwrap, unwrapEmpty } from './transport'
import type { components } from './schema'

export type Speech = components['schemas']['Speech']
export type SpeechProvider = components['schemas']['SpeechProvider']
export type SpeechProviderId = components['schemas']['SpeechProviderId']
export type SpeechProviderInput = components['schemas']['SpeechProviderInput']
export type AudioModel = components['schemas']['AudioModel']
export type ModelSource = { keyId: string } | { provider: SpeechProviderId }

export function audioModelsQuery(source: ModelSource) {
  return queryOptions({
    queryKey: ['audio-models', source],
    queryFn: ({ signal }) => 'keyId' in source
      ? unwrap(client.GET('/api/speech/live/models', { params: { query: { key_id: source.keyId } }, signal }))
      : unwrap(client.GET('/api/speech/providers/{id}/models', { params: { path: { id: source.provider } }, signal })),
    retry: false, refetchOnWindowFocus: false, refetchOnReconnect: false, gcTime: 0,
  })
}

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
export type LiveKey = components['schemas']['LiveKey']

export function addLiveKey(name: string, value: string) {
  return unwrap(client.POST('/api/speech/live/keys', { body: { command_id: crypto.randomUUID(), name, value } }))
}
/** Renames a key and, with `value`, replaces it. */
export function changeLiveKey(id: string, name: string, value: string | null) {
  return unwrap(client.PUT('/api/speech/live/keys/{id}', {
    params: { path: { id } }, body: { command_id: crypto.randomUUID(), name, value },
  }))
}
export function removeLiveKey(id: string) {
  return unwrapEmpty(client.DELETE('/api/speech/live/keys/{id}', {
    params: { path: { id }, query: { command_id: crypto.randomUUID() } },
  }))
}
export function orderLiveKeys(ids: string[]) {
  return unwrap(client.PUT('/api/speech/live/key-order', { body: { command_id: crypto.randomUUID(), ids } }))
}
export function testLiveKey(id: string) {
  return unwrap(client.POST('/api/speech/live/keys/{id}/test', { params: { path: { id } } }))
}
/** Opens a call in the conversation; the answer holds a pass for this one call. `cut` is the
 * call it goes on from, when its key's limit cut that one off. */
export function openLiveCall(threadId: string, cut: components['schemas']['LiveCut'] | null = null) {
  return unwrap(client.POST('/api/speech/live/calls', { body: { thread_id: threadId, cut } }))
}
/** Keeps one utterance of a call in its conversation; it starts no turn. */
export function keepSpoken(threadId: string, commandId: string, by: components['schemas']['CallSpeaker'], text: string): Promise<void> {
  return unwrapEmpty(client.POST('/api/threads/{id}/spoken', {
    params: { path: { id: threadId } }, body: { command_id: commandId, by, text },
  }))
}
