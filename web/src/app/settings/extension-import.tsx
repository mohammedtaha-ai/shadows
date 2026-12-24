import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef, useState, type FormEvent } from 'react'
import { addExtension, invalidateLibraryViews, type ExtensionKind } from '@/api/extensions'
import { attemptFor, type Attempt } from '@/api/command-id'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { ErrorLine } from '../error-line'
import { useMessages } from '@/i18n'
import { pluginsMessages } from './plugins-messages'

export function ExtensionImport({ kind, onDone }: { kind: ExtensionKind; onDone: () => void }) {
  const client = useQueryClient()
  const t = useMessages(pluginsMessages)
  const [path, setPath] = useState('')
  const [invalid, setInvalid] = useState<string | null>(null)
  const attempt = useRef<Attempt | null>(null)
  const locked = useRef(false)
  const add = useMutation({ retry: false,
    mutationFn: (source: string) => {
      attempt.current = attemptFor(attempt.current, { kind, path: source })
      return addExtension(attempt.current.commandId, kind, source)
    },
    onSuccess: async () => {
      attempt.current = null; setPath('')
      await invalidateLibraryViews(client)
      onDone()
    },
    onSettled: () => { locked.current = false },
  })
  function submit(event: FormEvent) {
    event.preventDefault()
    if (locked.current) return
    if (!path.trim()) return setInvalid(t('folderPathRequired'))
    setInvalid(null); locked.current = true; add.mutate(path.trim())
  }
  return <div className="space-y-4">
    <Button type="button" variant="ghost" aria-label={t('back')} disabled={add.isPending} onClick={onDone}><span aria-hidden="true" className="rtl:-scale-x-100">←</span></Button>
    <form onSubmit={submit} className="grid gap-4">
      <label className="grid gap-2 text-sm">{t('folderPath')}<Input aria-label={t('folderPath')} dir="ltr" autoFocus value={path} disabled={add.isPending} onChange={event => setPath(event.target.value)} /></label>
      <p className="text-xs text-muted-foreground">{t('folderHint')}</p>
      {invalid && <p role="alert">{invalid}</p>}
      {add.error && <ErrorLine error={add.error} />}
      <Button type="submit" disabled={add.isPending || !path.trim()}>{add.isPending ? t('adding') : t('add')}</Button>
    </form>
  </div>
}
