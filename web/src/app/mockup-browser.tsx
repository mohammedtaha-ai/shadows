import { tr } from '@/i18n'
import { SendDesign } from './design-handoff'
import { Nothing } from './home/section'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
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
import { ErrorLine } from './error-line'
import { framesDroppedQuery, inlinedPageQuery } from './mockup-inline'

export function MockupBrowser({ projectId, screenId, designThreadId, selection, onSelect, parentId }: {
  projectId: string
  screenId?: string
  designThreadId?: string
  selection: MockupSelection | null
  onSelect: (selection: MockupSelection) => void
  parentId?: string
}) {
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
  const versionPicker = selection && versions.length > 1 && (
    <select aria-label={tr('common.mockupVersion')} className={select} value={selection.revision}
      onChange={event => pick({ mockup_id: selection.mockup_id, revision: Number(event.target.value) })}>
      {!versions.some(item => item.revision === selection.revision) && <option value={selection.revision}>v{selection.revision}</option>}
      {versions.map(item => (
        <option key={item.revision} value={item.revision}>v{item.revision} · {item.approved_at ? tr('common.approved') : tr('common.draft')}</option>
      ))}
    </select>
  )
  return (
    <section className="@container flex h-full min-h-0 flex-col gap-3" aria-label={tr('common.mockupRevisions')}>
      {list.isError && <ErrorLine error={list.error} />}
      {list.isPending && <SkeletonContent label={tr('common.loadingMockups')} />}
      {list.data && items.length === 0 && <Nothing>{tr('common.noMockupsSavedYetAskTheDesigner')}</Nothing>}
      {items.length > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex max-w-full gap-1 overflow-x-auto rounded-lg bg-muted p-0.5">
            {screens.map(item => {
              const shown = selection?.mockup_id === item.mockup_id
              return (
                <Button key={item.mockup_id} size="sm" variant="ghost" title={item.screen_id} aria-pressed={shown}
                  className={shown ? 'bg-card shadow-sm hover:bg-card' : 'text-muted-foreground'} onClick={() => pick(item)}>
                  <bdi>{item.screen_name ?? item.screen_id}</bdi>
                  {items.some(other => other.mockup_id === item.mockup_id && other.approved_at) && <Check aria-label={tr('common.isApproved')} className="text-success" />}
                </Button>
              )
            })}
          </div>
          {trail.length > 0 && <Button size="sm" variant="ghost" onClick={() => {
            const back = trail.at(-1)!
            setTrail(trail.slice(0, -1))
            setMissing(undefined)
            onSelect(back)
          }}><ArrowLeft aria-hidden className="rtl:rotate-180" />{tr('common.back')}</Button>}
          {cursor !== undefined && <Button size="sm" variant="ghost" onClick={() => setCursor(undefined)}>{tr('common.firstPage')}</Button>}
          {list.data?.next != null && (
            <Button size="sm" variant="ghost" onClick={() => setCursor(list.data?.next ?? undefined)}>{tr('common.nextPage')}</Button>
          )}
        </div>
      )}
      {missing && <p role="status" className="text-sm text-warning">{tr('common.hasNoMockupYet', { missing })}</p>}
      {items.length > 0 && !selection && <Nothing>{tr('common.pickAScreenToSeeItsDesign')}</Nothing>}
      {selection && exact.isPending && <SkeletonContent label={tr('common.loadingMockupRevision')} />}
      {exact.isError && <ErrorLine error={exact.error} />}
      {revision && <RevisionPreview key={`${projectId}:${revision.mockup_id}:${revision.revision}`} projectId={projectId}
        versionPicker={versionPicker} revision={revision} parentId={parentId} onOpenScreen={screen => void openScreen(screen)} />}
    </section>
  )
}

const select = 'h-7 max-w-full rounded-lg border border-input bg-input-background px-2 text-xs'
const widths = { Desktop: '100%', Tablet: '820px', Phone: '390px' } as const
const WIDTH_NAMES = { Desktop: tr('common.desktop'), Tablet: tr('common.tablet'), Phone: tr('common.phone') }

function RevisionPreview({ projectId, revision, versionPicker, parentId, onOpenScreen }: {
  projectId: string; revision: MockupRevision; versionPicker: ReactNode; parentId?: string; onOpenScreen: (screen: string) => void
}) {
  const client = useQueryClient()
  const [file, setFile] = useState(revision.entry_file)
  // The page the frame shows moves with the design's own links; `opened` is what we asked for.
  const [opened, setOpened] = useState({ file: revision.entry_file, load: 0 })
  const [width, setWidth] = useState<keyof typeof widths>('Desktop')
  const frame = useRef<HTMLIFrameElement>(null)
  const { srcDoc, inlined, error } = useDesignFrame(projectId, revision, opened.file)
  const pages = revision.files.filter(item => item.media_type === 'text/html' && !item.path.startsWith('source/'))
  const open = (page: string) => {
    setFile(page)
    setOpened(before => ({ file: page, load: before.load + 1 }))
  }
  // A page we wrote in does not know its own name: it asks for another instead of going there.
  const openPage = (page: string) => { if (inlined && pages.some(item => item.path === page)) open(page) }
  const shown = (page: string) => { if (!inlined) setFile(page) }
  const heard = useRef({ onOpenScreen, openPage, shown })
  useEffect(() => { heard.current = { onOpenScreen, openPage, shown } })
  useEffect(() => {
    const hear = (event: MessageEvent) => {
      const told = event.data?.shadowsMockup
      const outer = frame.current?.contentWindow
      // Only this preview's inner frame is heard.
      if (!told || !outer || event.source !== outer.frames[0]) return
      if (typeof told.screen === 'string') heard.current.onOpenScreen(told.screen.slice(0, 40))
      if (typeof told.page === 'string') heard.current.shown(told.page || 'index.html')
      if (typeof told.open === 'string') heard.current.openPage(told.open)
    }
    window.addEventListener('message', hear)
    return () => window.removeEventListener('message', hear)
  }, [])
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
  const name = revision.screen_name ?? tr('common.screen', { screen_id: revision.screen_id })
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2 rounded-xl border border-border bg-card p-2 text-sm">
        <Link to="/projects/$projectId/state" params={{ projectId }}
          search={{ view: 'screens', element: revision.screen_id, revision: revision.screen_revision }}
          className="px-1.5 font-semibold hover:underline" title={tr('common.screenRevision', { screen_id: revision.screen_id, screen_revision: revision.screen_revision })}>
          <bdi>{name}</bdi>
        </Link>
        {versionPicker}
        {pages.length > 1 && (
          <select aria-label={tr('common.mockupPage')} value={file} className={select} onChange={event => open(event.target.value)}>
            {pages.map(page => <option key={page.path} value={page.path}>{page.path}</option>)}
          </select>
        )}
        <div role="group" aria-label={tr('common.previewWidth')} className="flex gap-0.5 rounded-lg bg-muted p-0.5">
          {(Object.keys(widths) as (keyof typeof widths)[]).map(option => {
            const Icon = DEVICES[option]
            return (
              <Button key={option} size="sm" variant="ghost" aria-pressed={option === width} title={WIDTH_NAMES[option]}
                className={option === width ? 'bg-card shadow-sm hover:bg-card' : 'text-muted-foreground'}
                onClick={() => setWidth(option)}><Icon aria-hidden /><span className="sr-only @xl:not-sr-only">{WIDTH_NAMES[option]}</span></Button>
            )
          })}
        </div>
        <Button size="icon-sm" variant="ghost" title={tr('common.reload')} onClick={() => open(file)}><RotateCw aria-hidden /><span className="sr-only">{tr('common.reload')}</span></Button>
        <About summary={revision.summary} />
        <div className="ms-auto flex items-center gap-2">
          {revision.approved_at ? (
            <p className="inline-flex items-center gap-1.5 px-1.5 text-success"><CircleCheck aria-hidden className="size-4" />{tr('common.approvedMockupV', { revision: revision.revision })}</p>
          ) : (
            <Button size="lg" disabled={approve.isPending || stale} onClick={() => approve.mutate()}>
              {tr('common.approveMockupV', { revision: revision.revision })}
            </Button>
          )}
        </div>
        {revision.approved_at && <SendDesign projectId={projectId} revision={revision} />}
      </div>
      {approve.error && <ErrorLine error={approve.error} />}
      {error && <ErrorLine error={error} />}
      {stale && (
        <p className="text-sm">
          {tr('common.screenChangedDraftKept')}{' '}
          {design.data?.design_origin === 'standalone' && design.data.removed_at == null ? (
            <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: revision.design_thread_id }}
              className="text-primary underline">{tr('common.reviewTargetsInThisDesigner')}</Link>
          ) : planner.data && !planner.data.removed_at ? (
            <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId: planner.data.id }}
            className="text-primary underline">{tr('common.backToPlanner')}</Link>
          ) : findingPlanner ? tr('common.findingThePlanner') : (
            <Link to="/projects/$projectId/new" params={{ projectId }} className="text-primary underline">{tr('common.openPlanner')}</Link>
          )}
        </p>
      )}
      <div className="flex min-h-[max(30rem,76dvh)] flex-1 flex-col rounded-xl border border-border bg-muted/40 p-2 sm:p-3">
        <iframe key={`${opened.file}:${opened.load}:${inlined}`} ref={frame} title={tr('common.mockupOfV', { name, revision: revision.revision })}
          sandbox="allow-scripts allow-forms" referrerPolicy="no-referrer"
          srcDoc={srcDoc}
          style={{ maxWidth: widths[width] }}
          className="mx-auto w-full flex-1 rounded-lg border border-border bg-white shadow-lg" />
      </div>
    </div>
  )
}

const DEVICES = { Desktop: Monitor, Tablet, Phone: Smartphone } as const

function About({ summary }: { summary: MockupRevision['summary'] }) {
  if (!summary?.purpose && !summary?.tokens?.length) return null
  const facts = [
    [tr('common.components'), summary.components], [tr('common.states'), summary.states], [tr('common.data'), summary.data],
    [tr('common.actions'), summary.actions?.map(action => action.leads_to ? `${action.label} → ${action.leads_to}` : action.label)],
  ] as const
  const colors = summary.tokens?.filter(token => !token.dark && CSS.supports('color', token.value)) ?? []
  return (
    <details className="relative">
      <summary className="flex h-7 cursor-pointer list-none items-center gap-1 rounded-lg px-2 text-[0.8rem] text-muted-foreground hover:bg-muted hover:text-foreground [&::-webkit-details-marker]:hidden">
        <Info aria-hidden className="size-3.5" />{tr('common.aboutThisDesign')}
      </summary>
      <div className="absolute start-0 top-full z-20 mt-2 max-h-72 w-[min(24rem,80vw)] space-y-1.5 overflow-auto rounded-xl border border-border bg-popover p-3 text-sm shadow-xl">
        {summary.purpose && <p dir="auto">{summary.purpose}</p>}
        {facts.map(([label, values]) => values?.length ? (
          <p key={label} dir="auto"><span className="text-muted-foreground">{label}:</span> {values.join(' · ')}</p>
        ) : null)}
        {colors.length > 0 && (
          <ul aria-label={tr('common.colours')} className="flex flex-wrap gap-1.5">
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

/** A Screen's approved design drawn small and still, for a map of screens; its name where there is none. */
export function MockupThumb({ projectId, screenId, name, width }: { projectId: string; screenId: string; name: string; width: number }) {
  const list = useQuery(mockupsQuery(projectId, { screen_id: screenId, limit: 50 }))
  const found = list.data?.items.find(item => item.approved_at)
  if (!found) return (
    <span className="flex h-full w-full flex-col items-center justify-center gap-1 px-3 text-center text-muted-foreground">
      <Monitor aria-hidden className="size-5 text-faint-foreground" />
      <span className="text-2xs">{list.isPending ? tr('common.loading') : list.data?.items.length ? tr('common.designNotApprovedYet') : tr('common.noDesignYet')}</span>
    </span>
  )
  return <ThumbFrame projectId={projectId} revision={found} name={name} width={width} />
}

function ThumbFrame({ projectId, revision, name, width }: { projectId: string; revision: MockupRevision; name: string; width: number }) {
  const { srcDoc, inlined } = useDesignFrame(projectId, revision, revision.entry_file)
  return (
    <iframe key={String(inlined)} title={tr('common.designOf', { name })} tabIndex={-1} aria-hidden sandbox="" referrerPolicy="no-referrer" loading="lazy"
      srcDoc={srcDoc}
      style={{ transform: `scale(${width / 1100})` }}
      className="pointer-events-none absolute top-0 left-0 h-[900px] w-[1100px] origin-top-left border-0 bg-white" />
  )
}

/** The page from the daemon, or written into the frame where the browser drops the frame's requests. */
function useDesignFrame(projectId: string, revision: MockupRevision, page: string) {
  const dropped = useQuery(framesDroppedQuery(projectId, revision)).data === true
  const written = useQuery({ ...inlinedPageQuery(projectId, revision, page), enabled: dropped })
  const inlined = dropped && written.data !== undefined
  const srcDoc = useMemo(() => inlined
    ? frameDocument(WRITTEN, `srcdoc="${written.data.replaceAll('&', '&amp;').replaceAll('"', '&quot;')}"`)
    : frameDocument(`frame-src ${mockupRoot(projectId, revision)}; style-src 'unsafe-inline'`,
        `src="${mockupPageUrl(projectId, revision, page)}"`),
  [inlined, written.data, projectId, revision, page])
  return { srcDoc, inlined, error: written.error }
}

// A written page lives under this policy too: what Core allows a design, without its own address.
const WRITTEN = `script-src data: blob: 'unsafe-inline' 'unsafe-eval'; style-src data: 'unsafe-inline';
  img-src data: blob:; font-src data:; media-src data: blob:; connect-src data: blob:; worker-src blob:;
  frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'`

// A page's own policy cannot stop it from navigating itself away, but its embedder's can: this
// outer document, which the design cannot change, lets the inner frame show this revision only.
function frameDocument(policy: string, page: string) {
  return `<!doctype html><meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; ${policy}">
    <style>html,body,iframe{width:100%;height:100%;margin:0;border:0;display:block}</style>
    <iframe title="Design" sandbox="allow-scripts allow-forms" referrerpolicy="no-referrer" ${page}></iframe>`
}
