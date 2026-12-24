import { SendDesign } from './design-handoff'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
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
  const [missing, setMissing] = useState<string>()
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
    const next = await mockupOf(client, projectId, screen).catch(() => null)
    setMissing(next ? undefined : screen)
    if (!next || !selection) return
    setTrail(trail => [...trail, selection])
    onSelect({ mockup_id: next.mockup_id, revision: next.revision })
  }
  return (
    <section className="flex h-full min-h-0 flex-col gap-3 p-4" aria-label={t('mockupRevisions')}>
      {list.isError && <ErrorLine error={list.error} />}
      {list.isPending && <SkeletonContent label={t('loadingMockups')} />}
      {list.data && items.length === 0 && <p className="text-sm text-muted-foreground">{t('noMockups')}</p>}
      {items.length > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          {screens.map(item => (
            <Button key={item.mockup_id} size="sm" variant="outline" title={item.screen_id}
              aria-pressed={selection?.mockup_id === item.mockup_id} onClick={() => pick(item)}>
              <bdi>{item.screen_name ?? item.screen_id}</bdi>
              {items.some(other => other.mockup_id === item.mockup_id && other.approved_at) && <span role="img" aria-label={t('stateApproved')}>✓</span>}
            </Button>
          ))}
          {cursor !== undefined && <Button size="sm" variant="ghost" onClick={() => setCursor(undefined)}>{t('firstPage')}</Button>}
          {list.data?.next != null && (
            <Button size="sm" variant="ghost" onClick={() => setCursor(list.data?.next ?? undefined)}>{t('nextPage')}</Button>
          )}
          {selection && versions.length > 1 && (
            <select aria-label={t('mockupVersion')} className={select} value={selection.revision}
              onChange={event => pick({ mockup_id: selection.mockup_id, revision: Number(event.target.value) })}>
              {!versions.some(item => item.revision === selection.revision) && <option value={selection.revision}>v{selection.revision}</option>}
              {versions.map(item => (
                <option key={item.revision} value={item.revision}>v{item.revision} · {item.approved_at ? t('stateApproved') : t('stateDraft')}</option>
              ))}
            </select>
          )}
          {trail.length > 0 && <Button size="sm" variant="ghost" onClick={() => {
            const back = trail.at(-1)!
            setTrail(trail.slice(0, -1))
            setMissing(undefined)
            onSelect(back)
          }}>{t('backToMockup')}</Button>}
        </div>
      )}
      {missing && <p role="status" className="text-sm">{t('noMockupFor', { screen: missing })}</p>}
      {selection && exact.isPending && <SkeletonContent label={t('loadingMockupRevision')} />}
      {exact.isError && <ErrorLine error={exact.error} />}
      {revision && <RevisionPreview key={`${projectId}:${revision.mockup_id}:${revision.revision}`} projectId={projectId}
        revision={revision} parentId={parentId} onOpenScreen={screen => void openScreen(screen)} />}
    </section>
  )
}

const select = 'max-w-full rounded-md border border-input bg-card p-1.5 text-sm'
const widths = { Desktop: '100%', Tablet: '820px', Phone: '390px' } as const
const WIDTH_KEYS = { Desktop: 'widthDesktop', Tablet: 'widthTablet', Phone: 'widthPhone' } as const satisfies Record<keyof typeof widths, string>

function RevisionPreview({ projectId, revision, parentId, onOpenScreen }: {
  projectId: string; revision: MockupRevision; parentId?: string; onOpenScreen: (screen: string) => void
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
      <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
        <Link to="/projects/$projectId/state" params={{ projectId }}
          search={{ view: 'screens', element: revision.screen_id, revision: revision.screen_revision }}
          className="text-primary underline" title={t('screenLink', { id: revision.screen_id, n: revision.screen_revision })}>
          <bdi>{name}</bdi>
        </Link>
        {revision.approved_at ? <p className="text-success">{t('approvedMockup', { n: revision.revision })}</p> : (
          <Button size="sm" disabled={approve.isPending || stale} onClick={() => approve.mutate()}>
            {t('approveMockup', { n: revision.revision })}
          </Button>
        )}
      </div>
      {revision.approved_at && <SendDesign projectId={projectId} revision={revision} />}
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
      <div className="flex flex-wrap items-center gap-2">
        {pages.length > 1 && (
          <select aria-label={t('mockupPage')} value={file} className={select} onChange={event => open(event.target.value)}>
            {pages.map(page => <option key={page.path} value={page.path} dir="ltr">{page.path}</option>)}
          </select>
        )}
        <div role="group" aria-label={t('previewWidth')} className="flex gap-1">
          {(Object.keys(widths) as (keyof typeof widths)[]).map(option => (
            <Button key={option} size="sm" variant={option === width ? 'outline' : 'ghost'} aria-pressed={option === width}
              onClick={() => setWidth(option)}>{t(WIDTH_KEYS[option])}</Button>
          ))}
        </div>
        <Button size="sm" variant="ghost" onClick={() => open(file)}>{t('reloadPreview')}</Button>
      </div>
      <About summary={revision.summary} />
      <iframe key={`${opened.file}:${opened.load}`} ref={frame} title={t('mockupFrame', { id: name, n: revision.revision })}
        sandbox="allow-scripts allow-forms" referrerPolicy="no-referrer"
        srcDoc={frameDocument(mockupRoot(projectId, revision), mockupPageUrl(projectId, revision, opened.file), t('interactiveDesign'))}
        style={{ maxWidth: widths[width] }}
        className="mx-auto min-h-[max(28rem,72dvh)] w-full flex-1 rounded-lg border border-border bg-white" />
    </div>
  )
}

function About({ summary }: { summary: MockupRevision['summary'] }) {
  const t = useMessages(designMessages)
  if (!summary?.purpose && !summary?.tokens?.length) return null
  const facts = [
    ['mockupComponents', summary.components], ['mockupStates', summary.states], ['mockupData', summary.data],
    ['mockupActions', summary.actions?.map(action => action.leads_to ? `${action.label} → ${action.leads_to}` : action.label)],
  ] as const
  const colors = summary.tokens?.filter(token => !token.dark && CSS.supports('color', token.value)) ?? []
  return (
    <details className="text-sm">
      <summary className="cursor-pointer text-muted-foreground">{t('aboutDesign')}</summary>
      <div className="mt-2 max-h-48 space-y-1 overflow-auto">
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
