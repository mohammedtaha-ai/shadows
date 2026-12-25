// One job: the live call's key and voice.
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { chooseLiveVoice, type LiveVoice, removeLiveKey, setLiveKey, type Speech, speechQuery, testLive } from '@/api/speech'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { ErrorLine } from '../../error-line'

export function LiveVoiceSettings({ live, select, onSpeech, onUnsavedChange }: {
  live: LiveVoice
  /** How this section's menus look. */
  select: string
  onSpeech: (speech: Speech) => void
  onUnsavedChange?: (unsaved: boolean) => void
}) {
  const client = useQueryClient()
  const [key, setKey] = useState('')
  useEffect(() => {
    onUnsavedChange?.(key !== '')
    return () => onUnsavedChange?.(false)
  }, [key, onUnsavedChange])
  const save = useMutation({
    mutationFn: async () => { const speech = await setLiveKey(key.trim()); return { speech, test: await testLive() } },
    onSuccess: ({ speech }) => { setKey(''); onSpeech(speech) },
  })
  const choose = useMutation({ mutationFn: chooseLiveVoice, onSuccess: onSpeech })
  const forget = useMutation({
    mutationFn: removeLiveKey,
    onSuccess: () => { save.reset(); return client.invalidateQueries({ queryKey: speechQuery.queryKey }) },
  })
  return (
    <section aria-label="Live call" className="space-y-3 rounded-xl border border-accent-line/35 bg-accent/10 p-4">
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1 space-y-1">
          <h3 className="text-sm font-semibold">Live call</h3>
          <p className="text-xs text-muted-foreground">
            Talk with the Planner, the Designer or your own agent as on a phone call. {live.label} is the voice; the agent keeps its own model and does the work.
          </p>
        </div>
        {live.key_set && <span className="rounded-full bg-success/15 px-2 py-0.5 text-2xs font-semibold text-success">Ready</span>}
      </div>
      <form className="flex flex-wrap items-end gap-2" onSubmit={event => { event.preventDefault(); save.mutate() }}>
        <label className="min-w-52 flex-1 space-y-1.5 text-sm">
          <span className="block font-medium">{live.label} API key</span>
          <Input type="password" autoComplete="off" dir="ltr" value={key} onChange={event => setKey(event.target.value)}
            placeholder={live.key_set ? 'Saved. Paste a new one to replace it.' : 'Paste the key'} />
        </label>
        <Button type="submit" size="sm" disabled={key.trim() === '' || save.isPending}>Save</Button>
        {live.key_set && <Button type="button" size="sm" variant="ghost" disabled={forget.isPending} onClick={() => forget.mutate()}>Remove key</Button>}
      </form>
      {save.data !== undefined && <p role="status" className={save.data.test.ok ? 'text-sm text-success' : 'text-sm text-destructive-foreground'}>{save.data.test.message}</p>}
      <label className="block space-y-1.5 text-sm">
        <span className="block font-medium">Voice</span>
        <select className={select} value={live.voice} disabled={choose.isPending} onChange={event => choose.mutate(event.target.value)}>
          {live.voices.map(voice => <option key={voice.id} value={voice.id}>{voice.id}: {voice.description}</option>)}
        </select>
      </label>
      {[save.error, choose.error, forget.error].map((error, index) => error !== null && <ErrorLine key={index} error={error} />)}
      <p className="text-xs text-muted-foreground">
        A key is free at aistudio.google.com/api-keys, with a small number of calls each day. On the free plan Google may use what is said to improve its products; on a paid plan it does not. Shadows keeps no recording.
      </p>
    </section>
  )
}
