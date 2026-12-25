import { SkeletonContent } from '@/components/ui/skeleton'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useParams } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { type SyntheticEvent, useRef, useState } from 'react'
import { addServer, codeKeys, codeServersQuery, removeServer, type ServerStatus, setServerOff } from '@/api/code'
import { type Attempt, attemptFor } from '@/api/command-id'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { ConfirmPanel } from '../../confirm-panel'
import { ErrorLine } from '../../error-line'
import { Ltr, useMessages } from '@/i18n'
import { codeMessages } from '../code-messages'

const STATE_KEY = {
  idle: 'stateIdle', starting: 'stateStarting', running: 'stateRunning', not_installed: 'stateNotInstalled', off: 'stateOff', failed: 'stateFailed',
} as const satisfies Record<ServerStatus['state']['state'], string>

const STATE_DOT: Record<ServerStatus['state']['state'], string> = {
  idle: 'bg-muted-foreground', starting: 'bg-amber-500', running: 'bg-emerald-500',
  not_installed: 'bg-muted-foreground', off: 'bg-border', failed: 'bg-red-500',
}

// Display names for the ids in Core's catalog (codebase/src/lsp/catalog.json);
// an added server or an id not listed here shows its id.
const LANGUAGE: Record<string, string> = {
  clangd: 'C and C++',
  'csharp-ls': 'C#',
  gopls: 'Go',
  jdtls: 'Java',
  'kotlin-lsp': 'Kotlin',
  lua: 'Lua',
  intelephense: 'PHP',
  pyright: 'Python',
  'ruby-lsp': 'Ruby',
  'rust-analyzer': 'Rust',
  'sourcekit-lsp': 'Swift',
  typescript: 'TypeScript',
}

const languageName = (id: string) => LANGUAGE[id] ?? id

export function CodeSection() {
  const { projectId } = useParams({ strict: false })
  const t = useMessages(codeMessages)
  if (!projectId) return <p role="status" className="text-sm text-muted-foreground">{t('openProject')}</p>
  return <Servers projectId={projectId} />
}

function Servers({ projectId }: { projectId: string }) {
  const t = useMessages(codeMessages)
  const servers = useQuery(codeServersQuery(projectId))
  const [open, setOpen] = useState(false)
  const [showMore, setShowMore] = useState(false)
  const [adding, setAdding] = useState(false)
  const wanted = servers.data?.filter(server => server.wanted) ?? []
  const others = servers.data?.filter(server => !server.wanted) ?? []
  const running = servers.data?.filter(server => server.state.state === 'running').length ?? 0
  const summary = running > 0 ? t('runningCount', { n: running }) : t('noneRunning')
  const list = (items: ServerStatus[]) => <ul aria-label={t('languageServers')} className="divide-y divide-border">
    {items.map(server => <ServerRow key={server.id} projectId={projectId} server={server} />)}
  </ul>
  return (
    <div className="divide-y divide-border">
      {servers.error && <ErrorLine error={servers.error} onRetry={() => void servers.refetch()} />}
      {servers.isPending && !servers.error && <SkeletonContent label={t('loadingServers')} />}
      {servers.data && <div className="py-3">
        <button
          type="button"
          aria-expanded={open}
          aria-label={t('languageServers')}
          className="flex w-full items-center gap-4 text-start"
          onClick={() => setOpen(value => !value)}
        >
          <span className="flex-1">
            <span className="block font-medium">{t('languageServers')}</span>
            <span className="block text-sm text-muted-foreground">{t('serversHelp')}</span>
          </span>
          <span className="text-sm text-muted-foreground">{summary}</span>
          <ChevronRight aria-hidden className={`size-4 text-muted-foreground transition-transform ${open ? 'rotate-90' : 'rtl:rotate-180'}`} />
        </button>
        {open && <div className="mt-3 space-y-3 ps-4">
          {list(wanted)}
          {others.length > 0 && !showMore && <button type="button" className="block text-sm text-muted-foreground underline" onClick={() => setShowMore(true)}>
            {t(others.length === 1 ? 'moreLanguage' : 'moreLanguages', { n: others.length })}
          </button>}
          {showMore && list(others)}
          {adding
            ? <AddServer projectId={projectId} />
            : <button type="button" className="block text-sm text-muted-foreground underline" onClick={() => setAdding(true)}>{t('addServerLink')}</button>}
        </div>}
      </div>}
    </div>
  )
}

function ServerRow({ projectId, server }: { projectId: string; server: ServerStatus }) {
  const t = useMessages(codeMessages)
  const client = useQueryClient()
  const [confirming, setConfirming] = useState(false)
  const attempt = useRef<Attempt | null>(null)
  const off = server.state.state === 'off'
  const name = languageName(server.id)
  const refresh = () => client.invalidateQueries({ queryKey: codeKeys.servers(projectId) })
  const toggle = useMutation({
    retry: false,
    mutationFn: (value: boolean) => {
      attempt.current = attemptFor(attempt.current, { server: server.id, off: value })
      return setServerOff(server.id, value, attempt.current.commandId)
    },
    onSuccess: async () => { attempt.current = null; setConfirming(false); await refresh() },
  })
  const remove = useMutation({
    retry: false,
    mutationFn: () => removeServer(server.id, crypto.randomUUID()),
    onSuccess: refresh,
  })
  return (
    <li className="space-y-2 py-3">
      <div className="flex flex-wrap items-center gap-3">
        <span className="flex-1 font-medium"><Ltr>{name}</Ltr></span>
        <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <span aria-hidden className={`size-2 rounded-full ${STATE_DOT[server.state.state]}`} />
          {t(STATE_KEY[server.state.state])}
        </span>
        <button
          type="button"
          role="switch"
          aria-checked={!off}
          aria-label={t('switchOnLabel', { name })}
          disabled={toggle.isPending}
          className="rounded-full border border-border px-3 py-1 text-xs aria-checked:pill-active"
          onClick={() => { if (off) toggle.mutate(false); else setConfirming(true) }}
        >{off ? t('off') : t('on')}</button>
        {server.added && <Button type="button" variant="outline" size="sm" disabled={remove.isPending} onClick={() => remove.mutate()}>{t('remove')}</Button>}
      </div>
      {server.state.state === 'failed' && server.state.error && <p className="text-xs text-muted-foreground"><Ltr>{server.state.error}</Ltr></p>}
      {confirming && <ConfirmPanel
        question={t('switchOffQuestion')}
        description={t('switchOffDescription')}
        error={toggle.error}
        confirmLabel={t('switchOff')}
        pending={toggle.isPending}
        pendingLabel={t('switchingOff')}
        onCancel={() => { setConfirming(false); toggle.reset(); attempt.current = null }}
        onConfirm={() => toggle.mutate(true)}
        presentation={{ kind: 'inline', ariaLabel: t('switchOffNamed', { name }), className: 'space-y-2 rounded-lg border border-border p-3 text-sm', heading: true }}
      />}
      {!confirming && toggle.error && <ErrorLine error={toggle.error} />}
      {remove.error && <ErrorLine error={remove.error} />}
    </li>
  )
}

function AddServer({ projectId }: { projectId: string }) {
  const t = useMessages(codeMessages)
  const client = useQueryClient()
  const empty = { id: '', command: '', args: '', extensions: '' }
  const [form, setForm] = useState(empty)
  const attempt = useRef<Attempt | null>(null)
  const set = (key: keyof typeof empty) => (event: { target: { value: string } }) => setForm(current => ({ ...current, [key]: event.target.value }))
  const extensions = form.extensions.split(',').map(value => value.trim()).filter(Boolean)
  const args = form.args.split(/\s+/).filter(Boolean)
  // Core checks the id, the command and each extension; its refusal is shown as it says it.
  const add = useMutation({
    retry: false,
    mutationFn: () => {
      const server = { id: form.id.trim(), command: form.command.trim(), args, extensions }
      attempt.current = attemptFor(attempt.current, server)
      return addServer(server, attempt.current.commandId)
    },
    onSuccess: async () => {
      attempt.current = null
      setForm(empty)
      await client.invalidateQueries({ queryKey: codeKeys.servers(projectId) })
    },
  })
  const submit = (event: SyntheticEvent) => { event.preventDefault(); add.mutate() }
  return (
    <form aria-label={t('addServerTitle')} onSubmit={submit} className="space-y-3 rounded-lg border border-border p-4">
      <h2 className="text-sm font-medium">{t('addServerTitle')}</h2>
      <label className="grid gap-1 text-sm">{t('serverId')}<Input dir="ltr" value={form.id} onChange={set('id')} /></label>
      <label className="grid gap-1 text-sm">{t('command')}<Input dir="ltr" value={form.command} onChange={set('command')} /></label>
      <label className="grid gap-1 text-sm">{t('arguments')}<Input dir="ltr" value={form.args} onChange={set('args')} /></label>
      <label className="grid gap-1 text-sm">{t('extensions')}<Input dir="ltr" value={form.extensions} placeholder=".ts, .tsx" onChange={set('extensions')} /></label>
      <p className="text-xs text-muted-foreground">{t('responsibility')}</p>
      {add.error && <ErrorLine error={add.error} />}
      <Button type="submit" disabled={add.isPending}>{t('addServerButton')}</Button>
    </form>
  )
}
