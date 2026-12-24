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
