// One job: what a project needs to run: its commands, variables, secrets and setup script.
import { Rich, tr } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { FileDown, Plus, Sparkles, X } from 'lucide-react'
import { useRef, useState, type ReactNode } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import {
  environmentQuery, saveEnvironment, saveEnvironmentAnswer, SETUP, suggestEnvironment, writeEnvironmentFile,
  type CommandKind, type EnvironmentContent, type EnvironmentView, type RunCommand,
} from '@/api/environment'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useEnvironment, type EnvironmentLive } from '@/stream'
import { ErrorLine } from '../error-line'
import { commandText, readCommand } from './command-text'
import { RunAddress, RunControls, RunState } from './run-controls'
import { Secrets } from './secrets'

type Content = Required<EnvironmentContent>
type Platform = 'linux' | 'macos' | 'windows'
const PLATFORMS: { id: Platform; label: string }[] = [
  { id: 'linux', label: tr('environment.linux') }, { id: 'macos', label: 'macOS' }, { id: 'windows', label: tr('environment.windows') },
]
const KINDS: { id: CommandKind; label: string }[] = [
  { id: 'dev', label: tr('environment.devServer') }, { id: 'test', label: tr('environment.tests') }, { id: 'build', label: tr('environment.build') }, { id: 'other', label: tr('environment.other') },
]
const field = 'h-8 rounded-lg border border-input bg-input-background px-2 text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50'

const whole = (content: EnvironmentContent): Content => ({
  variables: content.variables ?? [], secret_names: content.secret_names ?? [], setup: content.setup ?? {},
  commands: content.commands ?? [], dev_url: content.dev_url ?? null,
})

function newId(name: string, taken: readonly string[]): string {
  const base = name.toLowerCase().replace(/[^a-z0-9]+/gu, '-').replace(/^-+|-+$/gu, '').slice(0, 50) || 'command'
  let id = base === SETUP ? 'command' : base
  for (let n = 2; taken.includes(id); n += 1) id = `${base}-${n}`
  return id
}

function Section({ title, about, action, children }: { title: string; about: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="space-y-3">
      <div className="flex items-start justify-between gap-3">
        <div className="space-y-0.5">
          <h2 className="text-sm font-medium">{title}</h2>
          <p className="text-xs text-muted-foreground">{about}</p>
        </div>
        {action}
      </div>
      {children}
    </section>
  )
}

export function EnvironmentSettings({ projectId }: { projectId: string }) {
  const environment = useQuery(environmentQuery(projectId))
  const live = useEnvironment(projectId)
  if (environment.isPending) return <SkeletonContent label={tr('environment.readingTheEnvironment')} layout="detail" />
  if (environment.isError) return <ErrorLine error={environment.error} onRetry={() => void environment.refetch()} />
  return <Editor projectId={projectId} view={environment.data} live={live} />
}

function Editor({ projectId, view, live }: { projectId: string; view: EnvironmentView; live: EnvironmentLive }) {
  const cache = useQueryClient()
  // The edit and the revision it began from, so a change saved meanwhile is refused and not lost.
  const [draft, setDraft] = useState<{ from: number; content: Content } | null>(null)
  const [platform, setPlatform] = useState<Platform>(view.platform as Platform)
  const attempt = useRef<Attempt | null>(null)
  const content = draft?.content ?? whole(view.content)
  const edit = (change: Partial<Content>) => setDraft({ from: draft?.from ?? view.revision, content: { ...content, ...change } })
  const save = useMutation({
    retry: false,
    mutationFn: (next: { from: number; content: Content }) => {
      attempt.current = attemptFor(attempt.current, next)
      return saveEnvironment(projectId, attempt.current.commandId, next.from, next.content)
    },
    onSuccess: async saved => {
      attempt.current = null
      await saveEnvironmentAnswer(cache, projectId, saved)
      setDraft(null)
    },
  })
  const [found, setFound] = useState<string | null>(null)
  const suggest = useMutation({
    retry: false, mutationFn: () => suggestEnvironment(projectId),
    onSuccess: ({ content: offered, from }) => {
      const add = whole(offered)
      const same = (command: RunCommand) => `${command.folder ?? ''}\n${commandText(command.run)}`
      const known = new Set(content.commands.map(same))
      const ids = content.commands.map(command => command.id)
      const commands = add.commands.filter(command => !known.has(same(command))).map(command => {
        const id = newId(command.id, ids)
        ids.push(id)
        return { ...command, id }
      })
      const names = new Set([...content.variables.map(v => v.name), ...content.secret_names, ...view.secrets.map(s => s.name)])
      setFound(from.length === 0 ? tr('environment.noFileHereNamesACommand') : tr('environment.readFrom', { from: from.join(', ') }))
      if (from.length === 0) return
      edit({
        commands: [...content.commands, ...commands],
        variables: [...content.variables, ...add.variables.filter(v => !names.has(v.name))],
        secret_names: [...content.secret_names, ...add.secret_names.filter(name => !names.has(name))],
        setup: {
          linux: content.setup.linux ?? add.setup.linux, macos: content.setup.macos ?? add.setup.macos,
          windows: content.setup.windows ?? add.setup.windows,
        },
      })
    },
  })
  const file = useMutation({ retry: false, mutationFn: () => writeEnvironmentFile(projectId) })
  const unsaved = draft !== null ? tr('environment.saveYourChangesFirst') : undefined
  const update = (index: number, change: Partial<RunCommand>) =>
    edit({ commands: content.commands.map((command, at) => at === index ? { ...command, ...change } : command) })
  const changeVariable = (index: number, change: { name?: string; value?: string }) =>
    edit({ variables: content.variables.map((variable, at) => at === index ? { ...variable, ...change } : variable) })
  const hasScript = Boolean(view.content.setup?.[view.platform as Platform])

  return (
    <div className="space-y-8 pb-16">
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" variant="outline" disabled={suggest.isPending} onClick={() => suggest.mutate()}>
          <Sparkles />{suggest.isPending ? tr('environment.reading') : tr('environment.fillFromTheProjectsFiles')}
        </Button>
        <Button size="sm" variant="ghost" title={unsaved ?? tr('environment.writesShadowsEnvironmentJsonWithoutAny')}
          disabled={file.isPending || unsaved !== undefined || view.source === 'empty'} onClick={() => file.mutate()}
        ><FileDown />{tr('environment.writeToTheRepository')}</Button>
        {found !== null && <span role="status" className="text-xs text-muted-foreground">{found}</span>}
        {file.data && <span role="status" className="text-xs text-muted-foreground">{tr('environment.wrote', { path: file.data.path })}</span>}
      </div>
      {suggest.error && <ErrorLine error={suggest.error} />}
      {file.error && <ErrorLine error={file.error} />}
      {view.source === 'file' && draft === null && (
        <div className="surface-panel flex flex-wrap items-center justify-between gap-3 rounded-lg p-3 text-xs">
          <p className="max-w-md text-muted-foreground"><Rich text="environment.thisComesFromTheRepositorysShadows" parts={{ code: <code className="font-mono" /> }} /></p>
          <Button size="sm" disabled={save.isPending} onClick={() => save.mutate({ from: view.revision, content })}>{tr('environment.useIt')}</Button>
        </div>
      )}
      {view.file_error != null && <p role="alert" className="text-xs text-destructive-foreground">{view.file_error}</p>}

      <Section title={tr('environment.commands')} about={tr('environment.youAndTheAgentsRunTheseBy')}
        action={<Button size="sm" variant="outline" onClick={() => edit({ commands: [...content.commands, {
          id: newId('command', content.commands.map(c => c.id)), name: '', kind: content.commands.length === 0 ? 'dev' : 'other',
          run: { type: 'shell', line: '' }, folder: null, port: null, url: null, auto_start: false,
        }] })}><Plus />{tr('environment.add')}</Button>}
      >
        {content.commands.length === 0 && <p className="text-xs text-faint-foreground">{tr('environment.noneYet')}</p>}
        <ul className="space-y-2">
          {content.commands.map((command, index) => (
            <CommandRow key={index} command={command} address={<RunAddress run={live.runs[command.id]} />} onChange={change => update(index, change)}
              onRemove={() => edit({ commands: content.commands.filter((_, at) => at !== index) })}
            >
              <RunState run={live.runs[command.id]} />
              <RunControls projectId={projectId} command={command.id} name={command.name || command.id}
                run={live.runs[command.id]} disabled={unsaved} />
            </CommandRow>
          ))}
        </ul>
      </Section>

      <Section title={tr('environment.variables')} about={tr('environment.plainValuesEveryCommandCheckAndAgent')}
        action={<Button size="sm" variant="outline" onClick={() => edit({ variables: [...content.variables, { name: '', value: '' }] })}><Plus />{tr('environment.add')}</Button>}
      >
        {content.variables.length === 0 && <p className="text-xs text-faint-foreground">{tr('environment.noneYet')}</p>}
        <ul className="space-y-2">
          {content.variables.map((variable, index) => (
            <li key={index} className="flex items-center gap-2" dir="ltr">
              <Input aria-label={tr('environment.variableName')} placeholder="NAME" className="max-w-56 font-mono text-xs" value={variable.name}
                onChange={event => changeVariable(index, { name: event.target.value })} />
              <Input aria-label={tr('environment.valueOf3', { variable: variable.name || tr('environment.theVariable') })} placeholder={tr('environment.valueHint')} className="font-mono text-xs" value={variable.value}
                onChange={event => changeVariable(index, { value: event.target.value })} />
              <Button size="icon-sm" variant="ghost" aria-label={tr('environment.remove2', { variable: variable.name || 'variable' })}
                onClick={() => edit({ variables: content.variables.filter((_, at) => at !== index) })}><X /></Button>
            </li>
          ))}
        </ul>
      </Section>

      <Section title={tr('environment.secrets')} about={tr('environment.storedEncryptedAndNeverShownAgainCommands')}>
        <Secrets projectId={projectId} view={view} />
      </Section>

      {view.kept_from_agents.length > 0 && (
        <p className="text-xs text-muted-foreground">
          <Rich text="environment.wouldRedirectTheAgentsThemselvesSoOnly" values={{ count: view.kept_from_agents.length, kept_from_agents: view.kept_from_agents.join(', ') }} parts={{ span: <span className="font-mono" /> }} />
        </p>
      )}

      <Section title={tr('environment.setup')} about={tr('environment.preparesAFreshCheckoutDependencies')}
        action={hasScript ? <div className="flex items-center gap-2"><RunState run={live.runs[SETUP]} />
          <RunControls projectId={projectId} command={SETUP} name="setup" run={live.runs[SETUP]} disabled={unsaved} /></div> : undefined}
      >
        <div role="tablist" aria-label={tr('environment.operatingSystem')} className="flex gap-1">
          {PLATFORMS.map(({ id, label }) => (
            <Button key={id} role="tab" size="xs" variant={platform === id ? 'secondary' : 'ghost'} aria-selected={platform === id}
              onClick={() => setPlatform(id)}>{id === view.platform ? tr('environment.onThisMachine', { platform: label }) : label}</Button>
          ))}
        </div>
        <textarea dir="ltr" aria-label={tr('environment.setupScriptFor', { platform })} rows={5} spellCheck={false}
          className="w-full rounded-lg border border-input bg-input-background p-2.5 font-mono text-xs outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"
          placeholder={platform === 'windows' ? tr('environment.npmCi') : tr('environment.npmCiNpmRunDbMigrate')} value={content.setup[platform] ?? ''}
          onChange={event => edit({ setup: { ...content.setup, [platform]: event.target.value || null } })} />
      </Section>

      {draft !== null && (
        <div role="group" aria-label={tr('environment.unsavedChanges')} className="surface-panel sticky bottom-3 z-10 bg-background flex flex-wrap items-center justify-between gap-3 rounded-lg p-3 shadow-lg">
          <span className="text-xs text-muted-foreground">{tr('environment.unsavedChanges')}</span>
          <div className="flex gap-2">
            <Button size="sm" variant="ghost" disabled={save.isPending} onClick={() => { save.reset(); setFound(null); setDraft(null) }}>{tr('environment.discard')}</Button>
            <Button size="sm" disabled={save.isPending} onClick={() => save.mutate(draft)}>{save.isPending ? tr('environment.saving') : tr('environment.save')}</Button>
          </div>
          {save.error && <div className="basis-full"><ErrorLine error={save.error} /></div>}
        </div>
      )}
    </div>
  )
}

function CommandRow({ command, address, onChange, onRemove, children }: {
  command: RunCommand; address: ReactNode; onChange: (change: Partial<RunCommand>) => void; onRemove: () => void; children: ReactNode
}) {
  // Kept as typed: reading it as a command and writing it back would move the caret's text.
  const [text, setText] = useState(() => commandText(command.run))
  const name = command.name || command.id
  return (
    <li className="surface-panel space-y-2 rounded-lg p-3">
      <div className="flex items-center gap-2">
        <Input aria-label={tr('environment.commandName')} placeholder={tr('environment.nameSuchAsWeb')} className="max-w-48" value={command.name} onChange={event => onChange({ name: event.target.value })} />
        <select aria-label={tr('environment.kindOf', { name })} className={field} value={command.kind ?? 'other'} onChange={event => onChange({ kind: event.target.value as CommandKind })}>
          {KINDS.map(kind => <option key={kind.id} value={kind.id}>{kind.label}</option>)}
        </select>
        <div className="ms-auto flex items-center gap-2">{children}</div>
        <Button size="icon-sm" variant="ghost" aria-label={tr('environment.remove', { name })} onClick={onRemove}><X /></Button>
      </div>
      <Input aria-label={tr('environment.commandLineOf', { name })} dir="ltr" placeholder={tr('environment.npmRunDev')} className="font-mono text-xs" value={text}
        onChange={event => { setText(event.target.value); onChange({ run: readCommand(event.target.value) }) }} />
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-xs text-muted-foreground">
        <label className="flex items-center gap-2">{tr('environment.folder')}
          <Input dir="ltr" placeholder="." className="h-7 w-36 font-mono text-xs" value={command.folder ?? ''} onChange={event => onChange({ folder: event.target.value || null })} /></label>
        <label className="flex items-center gap-2">{tr('environment.port')}
          <Input inputMode="numeric" placeholder="—" className="h-7 w-20 font-mono text-xs" value={command.port ?? ''} onChange={event => {
            const port = Number(event.target.value.replace(/\D/gu, ''))
            onChange({ port: port > 0 && port < 65536 ? port : null })
          }} /></label>
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={command.auto_start ?? false} onChange={event => onChange({ auto_start: event.target.checked })} />
          {tr('environment.startWithShadows')}
        </label>
        <span className="ms-auto">{address}</span>
      </div>
    </li>
  )
}
