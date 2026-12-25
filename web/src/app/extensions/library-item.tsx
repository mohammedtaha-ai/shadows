// One job: the page of one library item: what it is, its trial, and running its check here.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, LoaderCircle } from 'lucide-react'
import { type ReactNode, useId, useRef } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { extensionsQuery, type ExtensionKind, type Item } from '@/api/extensions'
import { itemTrialQuery, tryItem, type ItemTrial, type Trial, type TrialFile, type Tried } from '@/api/item-trials'
import { writeSaved } from '@/api/saved-answer'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { trialMessages } from './trial-messages'
import { TriedLine } from './tried-line'

export function LibraryItem({ kind, item, onBack }: { kind: ExtensionKind; item: Item | undefined; onBack: () => void }) {
  const t = useMessages(trialMessages)
  const core = useCoreWords()
  return (
    <div className="space-y-5">
      <Button type="button" variant="ghost" size="sm" onClick={onBack} className="-ms-2 text-xs text-muted-foreground">
        <ArrowLeft aria-hidden className="size-3.5 rtl:-scale-x-100" />{t('toLibrary')}
      </Button>
      {item === undefined ? <p className="text-sm text-muted-foreground">{t('gone')}</p> : <>
        <header className="space-y-1">
          <h2 className="break-words text-lg font-semibold"><bdi>{item.name}</bdi></h2>
          <p className="text-sm text-muted-foreground"><bdi>{core.about(item)}</bdi></p>
        </header>
        <ItemTrialParts key={item.id} kind={kind} id={item.id} />
      </>}
    </div>
  )
}

function ItemTrialParts({ kind, id }: { kind: ExtensionKind; id: string }) {
  const t = useMessages(trialMessages)
  const shown = useQuery(itemTrialQuery(kind, id))
  if (shown.isPending) return <SkeletonContent label={t('readingTrial')} />
  if (shown.isError) return <ErrorLine error={shown.error} onRetry={() => void shown.refetch()} />
  const { trial, tried, problem } = shown.data
  if (trial == null) return <>
    <TriedLine tried={tried} />
    {problem != null && <p className="text-sm">{t('unusable')} <Ltr>{problem}</Ltr></p>}
  </>
  return <>
    <Part title={t('limitsTitle')}>
      <ul className="list-disc space-y-1 ps-5 text-sm">
        {trial.limits.map(limit => <li key={limit}><bdi>{limit}</bdi></li>)}
      </ul>
    </Part>
    <Part title={t('exampleTitle')}>
      <Text title={t('input')} file={trial.input} />
      <Text title={t('good')} file={trial.good} />
    </Part>
    <Check kind={kind} id={id} shown={shown.data} trial={trial} />
  </>
}

function Check({ kind, id, shown, trial }: { kind: ExtensionKind; id: string; shown: ItemTrial; trial: Trial }) {
  const t = useMessages(trialMessages)
  const cache = useQueryClient()
  const attempt = useRef<Attempt | null>(null)
  const run = useMutation({
    retry: false,
    mutationFn: () => {
      attempt.current = attemptFor(attempt.current, { kind, id, digest: shown.digest })
      return tryItem(kind, id, shown.digest, attempt.current.commandId)
    },
    onSuccess: async answer => {
      attempt.current = null
      await writeSaved<ItemTrial>(cache, itemTrialQuery(kind, id).queryKey, answer)
    },
    // Refused because the item changed, or cut off while the check goes on: either way it is read again.
    onError: () => cache.invalidateQueries({ queryKey: itemTrialQuery(kind, id).queryKey }),
    onSettled: () => cache.invalidateQueries({ queryKey: extensionsQuery.queryKey }),
  })
  const running = run.isPending || shown.running
  const { tried, output } = shown
  return (
    <Part title={t('checkTitle')}>
      <p className="text-sm">{t('checkRuns', { seconds: trial.seconds })}</p>
      <pre dir="ltr" className="whitespace-pre-wrap break-words rounded-lg bg-muted p-3 text-start font-mono text-xs">{written(trial)}</pre>
      <p className="text-xs text-muted-foreground">{t('checkReach')}</p>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2" role="status">
        <Button type="button" disabled={running} onClick={() => run.mutate()}>
          {running && <LoaderCircle aria-hidden className="animate-spin motion-reduce:animate-none" />}
          {running ? t('running') : t(tried == null ? 'run' : 'runAgain')}
        </Button>
        {!running && <TriedLine tried={tried} />}
      </div>
      {run.error && <ErrorLine error={run.error} />}
      {!running && tried != null && ranOnThis(tried) && <>
        <p className="text-xs text-muted-foreground">
          {t('ranOn', { seconds: (tried.took_ms / 1000).toFixed(1), system: `\u2068${tried.system}\u2069` })}
        </p>
        {output == null ? <p className="text-xs">{t('notKept')}</p>
          : output === '' ? <p className="text-xs text-muted-foreground">{t('printedNothing')}</p>
            : <Text title={t('printed')} file={{ path: '', text: output }} />}
      </>}
    </Part>
  )
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  const id = useId()
  return (
    <section aria-labelledby={id} className="surface-panel space-y-3 rounded-xl p-4">
      <h3 id={id} className="text-sm font-medium">{title}</h3>
      {children}
    </section>
  )
}

function Text({ title, file }: { title: string; file: TrialFile }) {
  return (
    <figure className="space-y-1">
      <figcaption className="flex flex-wrap gap-x-2 text-xs text-muted-foreground">
        <span>{title}</span>{file.path !== '' && <Ltr><code className="font-mono">{file.path}</code></Ltr>}
      </figcaption>
      <pre dir="auto" className="max-h-64 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-muted p-3 text-start font-mono text-xs">{file.text}</pre>
    </figure>
  )
}

/** An earlier version's answer is not this one's, and a check that never started took no time and printed nothing. */
function ranOnThis({ state, reason }: Tried): boolean {
  return state !== 'earlier_version' && reason?.why !== 'no_program' && reason?.why !== 'not_started'
}

/** The command as it runs: a word that would read as two is quoted. */
function written({ command }: Trial): string {
  return command.map(word => /^[\w@%+=:,./\\-]+$/.test(word) ? word : JSON.stringify(word)).join(' ')
}
