import { SendDesign } from './design-handoff'
import { Nothing } from './home/section'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { type ReactNode, useEffect, useRef, useState } from 'react'
import { ArrowLeft, Check, CircleCheck, Info, Monitor, RotateCw, Smartphone, Tablet } from 'lucide-react'
import { attemptFor, type Attempt } from '@/api/command-id'
import {
  approveMockup, invalidateMockups, mockupOf, mockupPageUrl, mockupRevisionQuery, mockupRoot, mockupsQuery,
  type MockupRevision, type MockupSelection,
} from '@/api/mockups'
import { ApiError } from '@/api/error'
import { threadQuery } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { designMessages } from './design-messages'
import { ErrorLine } from './error-line'
import { ReadLine } from './read-line'

export function MockupBrowser({ projectId, screenId, designThreadId, selection, onSelect, parentId }: {
  projectId: string
  screenId?: string
  designThreadId?: string
  selection: MockupSelection | null
  onSelect: (selection: MockupSelection) => void
  parentId?: string
}) {
  const t = useMessages(designMessages)
  const client = useQueryClient()
  const [cursor, setCursor] = useState<number>()
  // The designs walked through by pressing links, to go back over.
  const [trail, setTrail] = useState<MockupSelection[]>([])
  const [missing, setMissing] = useState<{ screen: string; error?: Error }>()
  const list = useQuery(mockupsQuery(projectId, { screen_id: screenId, design_thread_id: designThreadId, after: cursor }))
  const exact = useQuery(mockupRevisionQuery(projectId, selection))
  const revision = exact.data
  const items = list.data?.items ?? []
  const screens = items.filter((item, at) => items.findIndex(other => other.mockup_id === item.mockup_id) === at)
  const versions = items.filter(item => item.mockup_id === selection?.mockup_id)
  const pick = (next: MockupSelection) => {
    setTrail([])
    setMissing(undefined)
    onSelect({ mockup_id: next.mockup_id, revision: next.revision })
  }
  const openScreen = async (screen: string) => {
    let next: MockupSelection | null
    try { next = await mockupOf(client, projectId, screen) } catch (error) {
      setMissing({ screen, error: error instanceof Error ? error : new Error(String(error)) })
      return
    }
    setMissing(next ? undefined : { screen })
    if (!next || !selection) return
    setTrail(trail => [...trail, selection])
    onSelect({ mockup_id: next.mockup_id, revision: next.revision })
  }
  const versionPicker = selection && versions.length > 1 && (
    <select aria-label={t('mockupVersion')} className={select} value={selection.revision}
      onChange={event => pick({ mockup_id: selection.mockup_id, revision: Number(event.target.value) })}>
      {!versions.some(item => item.revision === selection.revision) && <option value={selection.revision}>v{selection.revision}</option>}
      {versions.map(item => (
        <option key={item.revision} value={item.revision}>v{item.revision} · {item.approved_at ? t('stateApproved') : t('stateDraft')}</option>
      ))}
    </select>
  )
  return (
    <section className="@container flex h-full min-h-0 flex-col gap-3" aria-label={t('mockupRevisions')}>
      <ReadLine read={list} />
      {list.isPending && <SkeletonContent label={t('loadingMockups')} />}
      {list.data && items.length === 0 && <Nothing>{t('noMockups')}</Nothing>}
      {items.length > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex max-w-full gap-1 overflow-x-auto rounded-lg bg-muted p-0.5">
            {screens.map(item => {
              const shown = selection?.mockup_id === item.mockup_id
              return (
                <Button key={item.mockup_id} size="sm" variant="ghost" title={item.screen_id} aria-pressed={shown}
                  className={shown ? 'bg-card shadow-sm hover:bg-card' : 'text-muted-foreground'} onClick={() => pick(item)}>
                  <bdi>{item.screen_name ?? item.screen_id}</bdi>
                  {items.some(other => other.mockup_id === item.mockup_id && other.approved_at) && <Check role="img" aria-label={t('stateApproved')} className="text-success" />}
                </Button>
              )
            })}
          </div>
          {trail.length > 0 && <Button size="sm" variant="ghost" onClick={() => {
            const back = trail.at(-1)!
            setTrail(trail.slice(0, -1))
            setMissing(undefined)
            onSelect(back)
          }}><ArrowLeft aria-hidden className="rtl:rotate-180" />{t('backToMockup')}</Button>}
          {cursor !== undefined && <Button size="sm" variant="ghost" onClick={() => setCursor(undefined)}>{t('firstPage')}</Button>}
          {list.data?.next != null && (
            <Button size="sm" variant="ghost" onClick={() => setCursor(list.data?.next ?? undefined)}>{t('nextPage')}</Button>
          )}
        </div>
      )}
      {missing?.error && <ErrorLine error={missing.error} onRetry={() => void openScreen(missing.screen)} />}
      {missing && !missing.error && <p role="status" className="text-sm text-warning">{t('noMockupFor', { screen: missing.screen })}</p>}
      {items.length > 0 && !selection && <Nothing>{t('pickScreen')}</Nothing>}
      {selection && exact.isPending && <SkeletonContent label={t('loadingMockupRevision')} />}
      <ReadLine read={exact} />
      {revision && <RevisionPreview key={`${projectId}:${revision.mockup_id}:${revision.revision}`} projectId={projectId}
        versionPicker={versionPicker} revision={revision} parentId={parentId} onOpenScreen={screen => void openScreen(screen)} />}
    </section>
  )
}

const select = 'h-7 max-w-full rounded-lg border border-input bg-input-background px-2 text-xs'
const widths = { Desktop: '100%', Tablet: '820px', Phone: '390px' } as const
const WIDTH_KEYS = { Desktop: 'widthDesktop', Tablet: 'widthTablet', Phone: 'widthPhone' } as const satisfies Record<keyof typeof widths, string>

function RevisionPreview({ projectId, revision, versionPicker, parentId, onOpenScreen }: {
  projectId: string; revision: MockupRevision; versionPicker: ReactNode; parentId?: string; onOpenScreen: (screen: string) => void
}) {
  const t = useMessages(designMessages)
  const client = useQueryClient()
  const [file, setFile] = useState(revision.entry_file)
  // The page the frame shows moves with the design's own links; `opened` is what we asked for.
  const [opened, setOpened] = useState({ file: revision.entry_file, load: 0 })
  const [width, setWidth] = useState<keyof typeof widths>('Desktop')
  const frame = useRef<HTMLIFrameElement>(null)
  const openScreen = useRef(onOpenScreen)
  useEffect(() => { openScreen.current = onOpenScreen })
  useEffect(() => {
    const hear = (event: MessageEvent) => {
      const told = event.data?.shadowsMockup
      const outer = frame.current?.contentWindow
      // Only this preview's inner frame is heard.
      if (!told || !outer || event.source !== outer.frames[0]) return
      if (typeof told.screen === 'string') openScreen.current(told.screen.slice(0, 40))
      if (typeof told.page === 'string') setFile(told.page || 'index.html')
    }
    window.addEventListener('message', hear)
    return () => window.removeEventListener('message', hear)
  }, [])
  const open = (page: string) => {
    setFile(page)
    setOpened(before => ({ file: page, load: before.load + 1 }))
  }
  const attempt = useRef<Attempt | null>(null)
  const approve = useMutation({
    mutationFn: () => {
      attempt.current = attemptFor(attempt.current, {
        id: revision.mockup_id, revision: revision.revision, screen: revision.screen_revision,
      })
      return approveMockup(projectId, revision, attempt.current.commandId)
    },
    onSuccess: () => {
      attempt.current = null
      return invalidateMockups(client, projectId)
    },
  })
  const stale = approve.error instanceof ApiError && approve.error.problem.kind === 'daemon'
    && approve.error.problem.code === 'REVISION_CONFLICT'
  const design = useQuery({ ...threadQuery(revision.design_thread_id), enabled: stale && !parentId })
  const plannerId = parentId ?? design.data?.design_parent_thread_id
  const planner = useQuery({ ...threadQuery(plannerId ?? ''), enabled: stale && Boolean(plannerId) })
  const findingPlanner = (!parentId && design.isPending) || (plannerId && planner.isPending)
  const pages = revision.files.filter(item => item.media_type === 'text/html' && !item.path.startsWith('source/'))
  const name = revision.screen_name ?? t('screenNamed', { id: revision.screen_id })
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2 rounded-xl border border-border bg-card p-2 text-sm">
        <Link to="/projects/$projectId/state" params={{ projectId }}
          search={{ view: 'screens', element: revision.screen_id, revision: revision.screen_revision }}
          className="px-1.5 font-semibold hover:underline" title={t('screenLink', { id: revision.screen_id, n: revision.screen_revision })}>
          <bdi>{name}</bdi>
        </Link>
        {versionPicker}
        {pages.length > 1 && (
          <select aria-label={t('mockupPage')} value={file} className={select} onChange={event => open(event.target.value)}>
            {pages.map(page => <option key={page.path} value={page.path} dir="ltr">{page.path}</option>)}
          </select>
        )}
        <div role="group" aria-label={t('previewWidth')} className="flex gap-0.5 rounded-lg bg-muted p-0.5">
          {(Object.keys(widths) as (keyof typeof widths)[]).map(option => {
            const Icon = DEVICES[option]
            return (
              <Button key={option} size="sm" variant="ghost" aria-pressed={option === width} title={t(WIDTH_KEYS[option])}
                className={option === width ? 'bg-card shadow-sm hover:bg-card' : 'text-muted-foreground'}
                onClick={() => setWidth(option)}><Icon aria-hidden /><span className="sr-only @xl:not-sr-only">{t(WIDTH_KEYS[option])}</span></Button>
            )
          })}
        </div>
        <Button size="icon-sm" variant="ghost" title={t('reloadPreview')} onClick={() => open(file)}><RotateCw aria-hidden /><span className="sr-only">{t('reloadPreview')}</span></Button>
        <About summary={revision.summary} />
        <div className="ms-auto flex items-center gap-2">
          {revision.approved_at ? (
            <p className="inline-flex items-center gap-1.5 px-1.5 text-success"><CircleCheck aria-hidden className="size-4" />{t('approvedMockup', { n: revision.revision })}</p>
          ) : (
            <Button size="lg" disabled={approve.isPending || stale} onClick={() => approve.mutate()}>
              {t('approveMockup', { n: revision.revision })}
            </Button>
          )}
        </div>
        {revision.approved_at && <SendDesign projectId={projectId} revision={revision} />}
      </div>
      {approve.error && <ErrorLine error={approve.error} />}
      {stale && (
        <p className="text-sm">
          {t('screenChanged')}{' '}
          {design.data?.design_origin === 'standalone' && design.data.removed_at == null ? (
            <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: revision.design_thread_id }}
              className="text-primary underline">{t('reviewTargets')}</Link>
          ) : planner.data && !planner.data.removed_at ? (
            <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: planner.data.id }}
            className="text-primary underline">{t('backToPlanner')}</Link>
          ) : findingPlanner ? t('findingPlanner') : (
            <Link to="/projects/$projectId/new" params={{ projectId }} className="text-primary underline">{t('openPlanner')}</Link>
          )}
        </p>
      )}
      <div className="flex min-h-[max(30rem,76dvh)] flex-1 flex-col rounded-xl border border-border bg-muted/40 p-2 sm:p-3">
        <iframe key={`${opened.file}:${opened.load}`} ref={frame} title={t('mockupFrame', { id: name, n: revision.revision })}
          sandbox="allow-scripts allow-forms" referrerPolicy="no-referrer"
          srcDoc={frameDocument(mockupRoot(projectId, revision), mockupPageUrl(projectId, revision, opened.file), t('interactiveDesign'))}
          style={{ maxWidth: widths[width] }}
          className="mx-auto w-full flex-1 rounded-lg border border-border bg-white shadow-lg" />
      </div>
    </div>
  )
}

const DEVICES = { Desktop: Monitor, Tablet, Phone: Smartphone } as const

function About({ summary }: { summary: MockupRevision['summary'] }) {
  const t = useMessages(designMessages)
  if (!summary?.purpose && !summary?.tokens?.length) return null
  const facts = [
    ['mockupComponents', summary.components], ['mockupStates', summary.states], ['mockupData', summary.data],
    ['mockupActions', summary.actions?.map(action => action.leads_to ? `${action.label} → ${action.leads_to}` : action.label)],
  ] as const
  const colors = summary.tokens?.filter(token => !token.dark && CSS.supports('color', token.value)) ?? []
  return (
    <details className="relative">
      <summary className="flex h-7 cursor-pointer list-none items-center gap-1 rounded-lg px-2 text-[0.8rem] text-muted-foreground hover:bg-muted hover:text-foreground [&::-webkit-details-marker]:hidden">
        <Info aria-hidden className="size-3.5" />{t('aboutDesign')}
      </summary>
      <div className="absolute start-0 top-full z-20 mt-2 max-h-72 w-[min(24rem,80vw)] space-y-1.5 overflow-auto rounded-xl border border-border bg-popover p-3 text-sm shadow-xl">
        {summary.purpose && <p dir="auto">{summary.purpose}</p>}
        {facts.map(([label, values]) => values?.length ? (
          <p key={label} dir="auto"><span className="text-muted-foreground">{t(label)}:</span> {values.join(' · ')}</p>
        ) : null)}
        {colors.length > 0 && (
          <ul aria-label={t('mockupColours')} className="flex flex-wrap gap-1.5">
            {colors.map(token => (
              <li key={token.name} title={`${token.name}: ${token.value}`} style={{ background: token.value }}
                className="size-5 rounded-full border border-border" />
            ))}
          </ul>
        )}
        {summary.notes && <p dir="auto">{summary.notes}</p>}
      </div>
    </details>
  )
}

// A page's own policy cannot stop it from navigating itself away, but its embedder's can: this
// outer document, which the design cannot change, lets the inner frame show this revision only.
function frameDocument(root: string, page: string, label: string) {
  const frameTitle = label.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;')
  return `<!doctype html><meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src ${root}; style-src 'unsafe-inline'">
    <style>html,body,iframe{width:100%;height:100%;margin:0;border:0;display:block}</style>
    <iframe title="${frameTitle}" sandbox="allow-scripts allow-forms" referrerpolicy="no-referrer" src="${page}"></iframe>`
}
