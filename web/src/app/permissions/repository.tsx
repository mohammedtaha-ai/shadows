// One job: what a project's own files want started or allowed, in Claude Code or by Git, and the person's yes or no to exactly that.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { type ReactNode, useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { ApiError } from '@/api/error'
import {
  answerRepositorySettings, type GitPrograms, gitWaits, repositorySettingsQuery, saveRepositorySettingsAnswer, type SettingsFile, type SettingsItem, settingsWait,
} from '@/api/repository-settings'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { repositoryMessages } from './repository-messages'

const EVENTS = {
  SessionStart: 'session_start', SessionEnd: 'session_end', UserPromptSubmit: 'prompt',
  PreToolUse: 'before_tool', PostToolUse: 'after_tool', Stop: 'stop',
} as const
const RULES = { allow: 'allow', additionalDirectories: 'folder', defaultMode: 'mode' } as const
const STARTS = new Set<SettingsItem['kind']>(['hook', 'server', 'helper', 'switch', 'plugin'])
/** By the last word of the key that names it in Git's settings. */
const GIT = { clean: 'git_clean', smudge: 'git_smudge', process: 'git_process', driver: 'git_driver' } as const
const FIRST = 8

const ASKS = {
  claude: { waits: 'waits', accepted: 'accepted', refused: 'refused', again: 'again', accept: 'accept', stop: 'stopLoading', unjudged: 'unjudged' },
  git: { waits: 'gitWaits', accepted: 'gitAccepted', refused: 'gitRefused', again: 'gitAgain', accept: 'gitAccept', stop: 'gitStop', unjudged: 'gitUnjudged' },
} as const

const known = <T extends object>(table: T, key: string): key is Extract<keyof T, string> => Object.hasOwn(table, key)

export function RepositoryPermissions({ projectId }: { projectId: string }) {
  const t = useMessages(repositoryMessages)
  const read = useQuery(repositorySettingsQuery(projectId))
  return <>
    {/* First: while it waits nothing starts here at all, and the other one stops nothing. */}
    {read.data !== undefined && read.data.git.files.length > 0 && (
      <section aria-labelledby="git-asks" className="space-y-3">
        <div className="space-y-1">
          <h2 id="git-asks" className="text-sm font-semibold">{t('gitTitle')}</h2>
          <p className="text-xs text-muted-foreground">{t('gitAbout')}</p>
        </div>
        <Asked projectId={projectId} of="git" asked={read.data.git} waits={gitWaits(read.data)} />
      </section>
    )}
    <section aria-labelledby="repository-asks" className="space-y-3">
      <div className="space-y-1">
        <h2 id="repository-asks" className="text-sm font-semibold">{t('title')}</h2>
        <p className="text-xs text-muted-foreground">{t('about')}</p>
      </div>
      {read.error !== null && <ErrorLine error={read.error} onRetry={read.isFetching ? undefined : () => void read.refetch()} />}
      {read.isPending && <SkeletonContent label={t('reading')} />}
      {read.data !== undefined && (read.data.files.length === 0
        ? <p className="text-sm text-muted-foreground">{t('nothing')}</p>
        : <Asked projectId={projectId} of="claude" asked={read.data} waits={settingsWait(read.data)} />)}
    </section>
  </>
}

/** One question with its own answer: `asked` is what was found of it, and its digest names just that. */
function Asked({ projectId, of, asked, waits }: { projectId: string; of: keyof typeof ASKS; asked: GitPrograms; waits: boolean }) {
  const t = useMessages(repositoryMessages)
  const words = ASKS[of]
  const cache = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const said = useRef<HTMLParagraphElement>(null)
  const answer = useMutation({
    retry: false,
    mutationFn: ({ digest, refuse }: { digest: string; refuse: boolean }) => {
      attempt.current = attemptFor(attempt.current, { digest, refuse })
      return answerRepositorySettings(projectId, attempt.current.commandId, digest, refuse)
    },
    onSuccess: async saved => {
      attempt.current = null
      await saveRepositorySettingsAnswer(cache, projectId, saved)
      said.current?.focus()
    },
    onError: error => { if (hasMoved(error)) void cache.invalidateQueries(repositorySettingsQuery(projectId)) },
  })
  const { digest, accepted, refused, files } = asked
  const saving = answer.isPending ? answer.variables.refuse ? 'refuse' : 'accept' : null
  return (
    <div className={`space-y-3 rounded-lg border p-3 ${waits ? 'border-warning/40' : 'border-border'}`}>
      <p ref={said} role="status" tabIndex={-1} className="text-sm font-medium outline-none">
        {t(words[accepted ? 'accepted' : refused ? 'refused' : 'waits'])}</p>
      {files.map(file => <FileAsks key={file.path} file={file} />)}
      <p className="text-xs text-muted-foreground">
        {files.some(file => file.items.some(item => STARTS.has(item.kind))) && <>{t('starts')} </>}{t(words.again)}{of === 'claude' && <> {t('open')}</>}</p>
      {digest == null ? <p role="alert" className="text-sm text-warning">{t(words.unjudged)}</p> : (
        <div className="flex flex-wrap gap-2">
          {!accepted && <Button type="button" size="sm" variant={refused ? 'outline' : 'default'} disabled={saving !== null}
            onClick={() => answer.mutate({ digest, refuse: false })}>{t(saving === 'accept' ? 'accepting' : refused ? 'acceptAfterAll' : words.accept)}</Button>}
          {!refused && <Button type="button" size="sm" variant="outline" disabled={saving !== null}
            onClick={() => answer.mutate({ digest, refuse: true })}>{t(saving === 'refuse' ? 'refusing' : accepted ? words.stop : 'refuse')}</Button>}
        </div>
      )}
      {answer.error && (hasMoved(answer.error) ? <p role="alert" className="text-sm text-warning">{t('moved')}</p> : <ErrorLine error={answer.error} />)}
    </div>
  )
}

/** Core takes an answer only to the files as they were shown. */
function hasMoved(error: Error): boolean {
  return error instanceof ApiError && error.problem.kind === 'daemon' && error.problem.code === 'SETTING_NOT_OFFERED'
}

function FileAsks({ file }: { file: SettingsFile }) {
  const t = useMessages(repositoryMessages)
  const [all, setAll] = useState(false)
  // What starts by itself comes first; the rest stays in the file's own order.
  const items = [...file.items].sort((a, b) => Number(STARTS.has(b.kind)) - Number(STARTS.has(a.kind)))
  const shown = all ? items : items.slice(0, FIRST)
  return (
    <div className="space-y-1.5">
      <h3 className="text-xs [overflow-wrap:anywhere] text-muted-foreground"><Ltr><code>{file.path}</code></Ltr></h3>
      {file.problem != null && <p className="text-sm text-warning">{t(file.problem)}</p>}
      {shown.length > 0 && <ul className="space-y-2 text-sm">{shown.map((item, at) => <Item key={at} item={item} />)}</ul>}
      {shown.length < items.length && <Button type="button" size="xs" variant="ghost" onClick={() => setAll(true)}>{t('showAll', { n: items.length })}</Button>}
    </div>
  )
}

function Item({ item }: { item: SettingsItem }) {
  const t = useMessages(repositoryMessages)
  // A name, a command or a path reads left to right inside either language.
  const own = (text: string) => `\u2066${text}\u2069`
  const row = (says: ReactNode, code?: string, more?: ReactNode) => (
    <li className="space-y-0.5 [overflow-wrap:anywhere]">
      <p>{says}</p>
      {code !== undefined && <p className="font-mono text-xs"><Ltr><code>{code}</code></Ltr></p>}
      {more !== undefined && <p className="text-xs text-muted-foreground">{more}</p>}
    </li>
  )
  switch (item.kind) {
    case 'hook': return row(
      known(EVENTS, item.event) ? t(EVENTS[item.event]) : t('other_event', { event: own(item.event) }), item.command,
      item.matcher ? t('only', { what: own(item.matcher) }) : undefined)
    case 'server': return row(t('server', { name: own(item.name) }), item.command,
      item.env.length > 0 ? t('given', { names: own(item.env.join(', ')) }) : undefined)
    case 'helper': return row(t('helper', { name: own(item.name) }), item.command)
    case 'git_program': {
      const when = item.name.split('.').at(-1) ?? ''
      return row(known(GIT, when) ? t(GIT[when]) : t('git_other'), item.command, <Ltr><code>{item.name}</code></Ltr>)
    }
    case 'permission': return row(known(RULES, item.name) ? t(RULES[item.name]) : t('rule', { name: own(item.name) }), item.rule)
    default: return row(t(item.kind, { name: own(item.name) }))
  }
}
