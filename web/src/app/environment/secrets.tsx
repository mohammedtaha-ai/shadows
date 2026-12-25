// One job: a project's secrets: their names, and a field that only writes.
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { KeyRound, Trash2 } from 'lucide-react'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { invalidateEnvironment, removeSecret, setSecret, type EnvironmentView } from '@/api/environment'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { ErrorLine } from '../error-line'
import { useMessages } from '@/i18n'
import { environmentMessages } from './messages'

export function Secrets({ projectId, view }: { projectId: string; view: EnvironmentView }) {
  const t = useMessages(environmentMessages)
  const [adding, setAdding] = useState('')
  const rows = [
    ...view.secrets.map(secret => ({ name: secret.name, set: true })),
    ...view.missing_secrets.map(name => ({ name, set: false })),
  ]
  if (!view.secrets_available) {
    return <p role="alert" className="text-xs text-destructive-foreground">{t('noKey')}</p>
  }
  return (
    <div className="space-y-2">
      <ul className="space-y-2">
        {rows.map(row => <SecretRow key={row.name} projectId={projectId} name={row.name} set={row.set}
          unreadable={view.unreadable_secrets.includes(row.name)} />)}
      </ul>
      <p className="max-w-2xl text-xs text-muted-foreground">{t('shortStays')}</p>
      <NewSecret key={rows.length} projectId={projectId} name={adding} onName={setAdding} />
    </div>
  )
}

function useSecret(projectId: string, done: () => void) {
  const cache = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  return useMutation({
    retry: false,
    // `null` removes. The value never enters the cache; it goes when the field does.
    mutationFn: async ({ name, value }: { name: string; value: string | null }) => {
      attempt.current = attemptFor(attempt.current, { name, value })
      if (value === null) await removeSecret(projectId, attempt.current.commandId, name)
      else await setSecret(projectId, attempt.current.commandId, name, value)
    },
    gcTime: 0,
    onSuccess: async () => { attempt.current = null; done(); await invalidateEnvironment(cache, projectId) },
  })
}

function SecretRow({ projectId, name, set, unreadable }: { projectId: string; name: string; set: boolean; unreadable: boolean }) {
  const t = useMessages(environmentMessages)
  const [value, setValue] = useState<string | null>(set ? null : '')
  const change = useSecret(projectId, () => setValue(null))
  return (
    <li className="space-y-1">
      <form className="flex items-center gap-2" onSubmit={event => { event.preventDefault(); if (value) change.mutate({ name, value }) }}>
        <KeyRound aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
        <span dir="ltr" className="w-52 truncate font-mono text-xs" title={name}>{name}</span>
        {value === null ? <>
          {unreadable
            ? <span role="alert" className="flex-1 text-xs text-destructive-foreground">{t('unreadable')}</span>
            : <span className="flex-1 text-xs text-muted-foreground">{t('isSet')}</span>}
          <Button type="button" size="sm" variant="ghost" onClick={() => setValue('')}>{t('replace')}</Button>
          <Button type="button" size="icon-sm" variant="ghost" aria-label={t('remove', { name })} disabled={change.isPending}
            onClick={() => change.mutate({ name, value: null })}><Trash2 /></Button>
        </> : <>
          <Input type="password" autoComplete="off" aria-label={t('valueOf', { name })} placeholder={set ? t('newValue') : t('notSetYet')} value={value}
            onChange={event => setValue(event.target.value)} className="flex-1 font-mono text-xs" />
          <Button type="submit" size="sm" disabled={value === '' || change.isPending}>{t('set')}</Button>
          {set && <Button type="button" size="sm" variant="ghost" onClick={() => setValue(null)}>{t('cancel')}</Button>}
        </>}
      </form>
      {change.error && <ErrorLine error={change.error} />}
    </li>
  )
}

function NewSecret({ projectId, name, onName }: { projectId: string; name: string; onName: (name: string) => void }) {
  const t = useMessages(environmentMessages)
  const [value, setValue] = useState('')
  const change = useSecret(projectId, () => { onName(''); setValue('') })
  return (
    <form className="space-y-1" onSubmit={event => { event.preventDefault(); if (name && value) change.mutate({ name, value }) }}>
      <div className="flex items-center gap-2" dir="ltr">
        <Input aria-label={t('newSecretName')} placeholder="STRIPE_SECRET_KEY" className="max-w-56 font-mono text-xs" value={name}
          onChange={event => onName(event.target.value.trim())} />
        <Input type="password" autoComplete="off" aria-label={t('newSecretValue')} placeholder={t('value')} className="font-mono text-xs" value={value}
          onChange={event => setValue(event.target.value)} />
        <Button type="submit" size="sm" variant="outline" disabled={!name || !value || change.isPending}>{t('addSecret')}</Button>
      </div>
      {change.error && <ErrorLine error={change.error} />}
    </form>
  )
}
