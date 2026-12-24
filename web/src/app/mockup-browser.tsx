import { SendDesign } from './design-handoff'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import {
  approveMockup, invalidateMockups, mockupPreviewQuery, mockupRevisionQuery, mockupsQuery,
  type MockupRevision, type MockupSelection,
} from '@/api/mockups'
import { ApiError } from '@/api/error'
import { threadQuery } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from './error-line'
import { useMessages } from '@/i18n'
import { designMessages } from './design-messages'

export function MockupBrowser({ projectId, screenId, designThreadId, selection, onSelect, parentId }: {
  projectId: string
  screenId?: string
  designThreadId?: string
  selection: MockupSelection | null
  onSelect: (selection: MockupSelection) => void
  parentId?: string
}) {
  const t = useMessages(designMessages)
  const [cursor, setCursor] = useState<number>()
  const list = useQuery(mockupsQuery(projectId, { screen_id: screenId, design_thread_id: designThreadId, after: cursor }))
  const exact = useQuery(mockupRevisionQuery(projectId, selection))
  const revision = exact.data
  return (
    <section className="flex h-full min-h-0 flex-col gap-3 p-4" aria-label={t('mockupRevisions')}>
      {list.isError && <ErrorLine error={list.error} />}
      {list.isPending && <SkeletonContent label={t('loadingMockups')} />}
      {list.data && list.data.items.length === 0 && <p className="text-sm text-muted-foreground">{t('noMockups')}</p>}
      {list.data && list.data.items.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {list.data.items.map(item => (
            <Button key={`${item.mockup_id}:${item.revision}`} size="sm" variant="outline"
              aria-pressed={selection?.mockup_id === item.mockup_id && selection.revision === item.revision}
              onClick={() => onSelect({ mockup_id: item.mockup_id, revision: item.revision })}>
              {t('mockupButton', { screen: item.screen_id, revision: item.revision, state: item.approved_at ? t('stateApproved') : t('stateDraft') })}
            </Button>
          ))}
          {cursor !== undefined && <Button size="sm" variant="ghost" onClick={() => setCursor(undefined)}>{t('firstPage')}</Button>}
          {list.data.next != null && (
            <Button size="sm" variant="ghost" onClick={() => setCursor(list.data?.next ?? undefined)}>{t('nextPage')}</Button>
          )}
        </div>
      )}
      {selection && exact.isPending && <SkeletonContent label={t('loadingMockupRevision')} />}
      {exact.isError && <ErrorLine error={exact.error} />}
      {revision && <RevisionPreview key={`${projectId}:${revision.mockup_id}:${revision.revision}`} projectId={projectId}
        revision={revision} parentId={parentId} />}
    </section>
  )
}

function RevisionPreview({ projectId, revision, parentId }: {
  projectId: string; revision: MockupRevision; parentId?: string
}) {
  const t = useMessages(designMessages)
  const client = useQueryClient()
  const [file, setFile] = useState(revision.entry_file)
  const [interactive, setInteractive] = useState(false)
  const [reload, setReload] = useState(0)
  const preview = useQuery(mockupPreviewQuery(projectId, revision, file))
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
  const pages = revision.files.filter(item => item.media_type === 'text/html')
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
        <Link to="/projects/$projectId/state" params={{ projectId }}
          search={{ view: 'screens', element: revision.screen_id, revision: revision.screen_revision }}
          className="text-primary underline" title={t('screenRevision', { n: revision.screen_revision })}>
          {t('screenLink', { id: revision.screen_id, n: revision.screen_revision })}
        </Link>
        {revision.approved_at ? <p className="text-success">{t('approvedMockup', { n: revision.revision })}</p> : (
          <Button size="sm" disabled={approve.isPending || stale || !preview.isSuccess} onClick={() => approve.mutate()}>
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
        <select aria-label={t('mockupPage')} value={file} onChange={event => {
          setInteractive(false)
          setFile(event.target.value)
        }}
          className="max-w-full rounded-md border border-input bg-card p-1.5 text-sm">
          {pages.map(page => <option key={page.path} value={page.path} dir="ltr">{page.path}</option>)}
        </select>
        <Button size="sm" variant="outline" disabled={!preview.isSuccess}
          onClick={() => setInteractive(active => !active)}>
          {interactive ? t('stopJavaScript') : t('runJavaScript')}
        </Button>
        <Button size="sm" variant="ghost" disabled={preview.isFetching} onClick={() => {
          setInteractive(false)
          setReload(value => value + 1)
          void preview.refetch()
        }}>
          {t('reloadPreview')}
        </Button>
      </div>
      {interactive && <p className="text-xs text-muted-foreground" role="status">
        {t('interactiveNote')}
      </p>}
      {preview.isPending && <SkeletonContent label={t('loadingPreview')} />}
      {preview.isError && <ErrorLine error={preview.error} />}
      {preview.isSuccess && (
        <iframe key={`${file}:${interactive}:${reload}`} title={t('mockupFrame', { id: revision.screen_id, n: revision.revision })}
          sandbox={interactive ? 'allow-scripts' : ''} referrerPolicy="no-referrer"
          srcDoc={interactive ? interactiveDocument(preview.data, t('interactiveDesign')) : preview.data}
          className="min-h-[28rem] w-full flex-1 rounded-lg border border-border bg-white" />
      )}
    </div>
  )
}

// Keep navigation restrictions in a separate document the design cannot modify.
// The inner document also has Core's CSP. Neither frame shares the app's origin.
function interactiveDocument(html: string, label: string) {
  const content = html.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;')
  const frameTitle = label.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;')
  return `<!doctype html><meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src about:; script-src 'unsafe-inline' data:; style-src 'unsafe-inline'; img-src data:; connect-src 'none'; base-uri 'none'; form-action 'none'; worker-src 'none'">
    <style>html,body,iframe{width:100%;height:100%;margin:0;border:0;display:block}</style>
    <iframe title="${frameTitle}" sandbox="allow-scripts" referrerpolicy="no-referrer" srcdoc="${content}"></iframe>`
}
