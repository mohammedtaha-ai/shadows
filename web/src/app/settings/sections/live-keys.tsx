// One job: the live call's keys: their order, their states, and adding, changing and testing them.
import { tr } from '@/i18n'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { ArrowDown, ArrowUp } from 'lucide-react'
import { useEffect, useState } from 'react'
import { addLiveKey, audioModelsQuery, changeLiveKey, type LiveKey, type LiveVoice, orderLiveKeys, removeLiveKey, type Speech, speechQuery, testLiveKey } from '@/api/speech'
import { clock, sentences } from '@/app/live'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { cn } from 'cn'
import { ErrorLine } from '../../error-line'

const BADGE: Record<LiveKey['state'], string> = {
  works: 'bg-success/15 text-success',
  limited: 'bg-warning/15 text-warning',
  refused: 'bg-destructive/15 text-destructive-foreground',
  untried: 'bg-muted text-muted-foreground',
}

function state(key: LiveKey): string {
  switch (key.state) {
    case 'works': return tr('settings.keyWorks')
    case 'refused': return tr('settings.keyRefused')
    case 'untried': return tr('settings.keyNotTried')
    case 'limited': return key.limited_until == null ? tr('settings.keyLimited') : tr('settings.keyLimitedUntil', { time: clock(key.limited_until) })
  }
}

export function LiveKeys({ live, onSpeech, onUnsavedChange }: {
  live: LiveVoice
  onSpeech: (speech: Speech) => void
  onUnsavedChange?: (unsaved: boolean) => void
}) {
  const client = useQueryClient()
  const refresh = () => client.invalidateQueries({ queryKey: speechQuery.queryKey })
  const [name, setName] = useState('')
  const [value, setValue] = useState('')
  const [editing, setEditing] = useState<string | null>(null)
  const [edited, setEdited] = useState(false)
  const unsaved = name !== '' || value !== '' || (editing !== null && edited)
  useEffect(() => {
    onUnsavedChange?.(unsaved)
    return () => onUnsavedChange?.(false)
  }, [unsaved, onUnsavedChange])
  const test = useMutation({ mutationFn: testLiveKey, onSettled: refresh })
  const add = useMutation({
    mutationFn: () => addLiveKey(name.trim(), value.trim()),
    onSuccess: speech => {
      const known = new Set(live.keys.map(key => key.id))
      const added = speech.live.keys.find(key => !known.has(key.id))
      setName('')
      setValue('')
      onSpeech(speech)
      if (added !== undefined) test.mutate(added.id)
    },
  })
  const order = useMutation({ mutationFn: orderLiveKeys, onSuccess: onSpeech, onError: refresh })
  const move = (at: number, by: -1 | 1) => {
    const ids = live.keys.map(key => key.id)
    ids.splice(at + by, 0, ...ids.splice(at, 1))
    order.mutate(ids)
  }
  const close = () => { setEditing(null); setEdited(false) }
  return (
    <div className="space-y-3">
      {live.keys.length > 0 && (
        <ol aria-label={tr('settings.keysInOrder')} className="divide-y divide-border rounded-xl border border-border bg-card">
          {live.keys.map((key, at) => (
            <li key={key.id} className="space-y-2 px-3 py-2.5">
              <div className="flex flex-wrap items-center gap-x-2 gap-y-1.5">
                <span className="flex min-w-40 flex-1 flex-wrap items-center gap-2">
                  <span dir="auto" className="text-sm font-medium wrap-anywhere">{key.name}</span>
                  <span className={cn('rounded-full px-2 py-0.5 text-2xs font-semibold', BADGE[key.state])}>{state(key)}</span>
                </span>
                <span className="flex items-center gap-1">
                  {live.keys.length > 1 && <>
                    <Button type="button" size="icon-sm" variant="ghost" disabled={at === 0 || order.isPending} onClick={() => move(at, -1)}
                      aria-label={tr('settings.tryKeyEarlier', { name: key.name })} title={tr('settings.tryKeyEarlier', { name: key.name })}><ArrowUp aria-hidden /></Button>
                    <Button type="button" size="icon-sm" variant="ghost" disabled={at === live.keys.length - 1 || order.isPending} onClick={() => move(at, 1)}
                      aria-label={tr('settings.tryKeyLater', { name: key.name })} title={tr('settings.tryKeyLater', { name: key.name })}><ArrowDown aria-hidden /></Button>
                  </>}
                  <Button type="button" size="sm" variant="outline" disabled={test.isPending} aria-label={tr('settings.testKey', { name: key.name })} onClick={() => test.mutate(key.id)}>{tr('settings.test')}</Button>
                  <Button type="button" size="sm" variant="ghost" aria-expanded={editing === key.id} aria-label={tr('settings.editKey', { name: key.name })}
                    disabled={editing !== null && editing !== key.id} onClick={() => editing === key.id ? close() : setEditing(key.id)}>{tr('settings.edit')}</Button>
                </span>
              </div>
              {editing === key.id && <KeyForm held={key} onEdited={setEdited} onSpeech={onSpeech} onRemoved={refresh} onClose={() => { test.reset(); close() }} />}
              {test.variables === key.id && test.data !== undefined && (
                <p role="status" className={cn('text-xs', test.data.ok ? 'text-success' : 'text-destructive-foreground')}>{sentences(test.data.message)}</p>
              )}
            </li>
          ))}
        </ol>
      )}
      {[order.error, test.error].map((error, index) => error !== null && <ErrorLine key={index} error={error} />)}
      <form className="flex flex-wrap items-end gap-2" onSubmit={event => { event.preventDefault(); add.mutate() }}>
        <label className="w-36 space-y-1.5 text-sm">
          <span className="block font-medium">{tr('settings.keyName')}</span>
          <Input dir="auto" maxLength={40} value={name} onChange={event => setName(event.target.value)} placeholder={tr('settings.keyNameExample')} />
        </label>
        <label className="min-w-44 flex-1 space-y-1.5 text-sm">
          <span className="block font-medium">{tr('settings.apiKey2', { live: live.label })}</span>
          <Input type="password" autoComplete="off" dir="ltr" value={value} onChange={event => setValue(event.target.value)} placeholder={tr('settings.pasteTheKey')} />
        </label>
        <Button type="submit" size="sm" disabled={name.trim() === '' || value.trim() === '' || add.isPending}>{tr('settings.addKey')}</Button>
      </form>
      {add.error !== null && <ErrorLine error={add.error} />}
    </div>
  )
}

function KeyForm({ held, onEdited, onSpeech, onRemoved, onClose }: {
  held: LiveKey
  onEdited: (edited: boolean) => void
  onSpeech: (speech: Speech) => void
  onRemoved: () => Promise<unknown>
  onClose: () => void
}) {
  const [name, setName] = useState(held.name)
  const client = useQueryClient()
  const [value, setValue] = useState('')
  const edited = name.trim() !== held.name || value.trim() !== ''
  useEffect(() => { onEdited(edited) }, [edited, onEdited])
  const save = useMutation({
    mutationFn: () => changeLiveKey(held.id, name.trim(), value.trim() === '' ? null : value.trim()),
    onSuccess: speech => {
      if (value !== '') void client.resetQueries({ queryKey: audioModelsQuery({ keyId: held.id }).queryKey })
      onSpeech(speech)
      onClose()
    },
  })
  const remove = useMutation({
    mutationFn: () => removeLiveKey(held.id),
    onSuccess: async () => { await onRemoved(); onClose() },
  })
  return (
    <form className="space-y-2 pb-1" onSubmit={event => { event.preventDefault(); save.mutate() }}>
      <div className="flex flex-wrap gap-2">
        <label className="w-36 space-y-1.5 text-sm">
          <span className="block font-medium">{tr('settings.keyName')}</span>
          <Input dir="auto" maxLength={40} value={name} onChange={event => setName(event.target.value)} />
        </label>
        <label className="min-w-44 flex-1 space-y-1.5 text-sm">
          <span className="block font-medium">{tr('settings.replaceKey')}</span>
          <Input type="password" autoComplete="off" dir="ltr" value={value} onChange={event => setValue(event.target.value)} placeholder={tr('settings.emptyKeepsTheKey')} />
        </label>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" size="sm" disabled={!edited || name.trim() === '' || save.isPending}>{tr('settings.save')}</Button>
        <Button type="button" size="sm" variant="ghost" onClick={onClose}>{tr('settings.cancel')}</Button>
        <Button type="button" size="sm" variant="destructive" className="ms-auto" disabled={remove.isPending} onClick={() => remove.mutate()}>{tr('settings.removeKey')}</Button>
      </div>
      {[save.error, remove.error].map((error, index) => error !== null && <ErrorLine key={index} error={error} />)}
    </form>
  )
}
