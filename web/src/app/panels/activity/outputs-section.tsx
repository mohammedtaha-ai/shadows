// One job: what the agents handed over here: the files this conversation edited, the designs and the pictures.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { FileCode2, Image, Package } from 'lucide-react'
import { mockupsQuery, type MockupRevision } from '@/api/mockups'
import { attachmentUrl, threadsQuery } from '@/api/threads'
import { editsOf, ImageZoom, useEntryHistory } from '@/app/conversation'
import { ErrorLine } from '../../error-line'
import { usePanels } from '../panels-context'
import { Counts, type Folds, Quiet, Rows, rowButton, Section } from './section'

const SHOWN = 6

export function OutputsSection({ projectId, threadId, folds }: { projectId: string; threadId?: string; folds: Folds }) {
  return threadId === undefined
    ? <Outputs projectId={projectId} folds={folds} />
    : <ConversationOutputs projectId={projectId} threadId={threadId} folds={folds} />
}

function ConversationOutputs({ projectId, threadId, folds }: { projectId: string; threadId: string; folds: Folds }) {
  const entries = useEntryHistory(threadId).data ?? []
  const threads = useQuery(threadsQuery(projectId)).data ?? []
  // A design session's mockups belong to the conversation it was opened from.
  const here = new Set([threadId, ...threads.filter(thread => thread.design_parent_thread_id === threadId).map(thread => thread.id)])
  const pictures = entries.flatMap(entry => entry.attachments.map(image => ({ ...image, threadId: entry.thread_id })))
  return <Outputs projectId={projectId} folds={folds} from={here} files={editsOf(entries)} pictures={pictures} />
}

/** The newest revision of each mockup; Core answers newest first. */
function newest(items: readonly MockupRevision[]): MockupRevision[] {
  return items.filter((item, at) => items.findIndex(other => other.mockup_id === item.mockup_id) === at)
}

function Outputs({ projectId, folds, from, files = [], pictures = [] }: {
  projectId: string
  folds: Folds
  /** The conversations whose designs belong here; all of the project's when absent. */
  from?: ReadonlySet<string>
  files?: ReturnType<typeof editsOf>
  pictures?: readonly { id: string; name?: string | null; threadId: string }[]
}) {
  const { open } = usePanels()
  const list = useQuery(mockupsQuery(projectId, { limit: 50 }))
  const mockups = newest((list.data?.items ?? []).filter(item => from === undefined || from.has(item.design_thread_id)))
  const count = mockups.length + files.length + pictures.length
  return (
    <Section id="outputs" title={tr('panels.outputs')} icon={Package} folds={folds} holds={count > 0}
      summary={count > 0 ? count : list.isPending ? undefined : tr('panels.none')}>
      {list.isError && <div className="p-3"><ErrorLine error={list.error} onRetry={() => void list.refetch()} /></div>}
      <Rows>
        {mockups.slice(0, SHOWN).map(item => (
          <li key={item.mockup_id}>
            <button type="button" className={rowButton} onClick={() => open('mockups', { mockup_id: item.mockup_id, revision: item.revision })}>
              <Image aria-hidden className="size-4 shrink-0 text-accent-line" />
              <bdi className="min-w-0 flex-1 truncate text-[13px]">{item.screen_name ?? item.screen_id}</bdi>
              <span className="shrink-0 text-xs text-muted-foreground">v{item.revision} · {item.approved_at ? tr('panels.approved') : tr('panels.draft')}</span>
            </button>
          </li>
        ))}
        {files.slice(-SHOWN).map(file => (
          <li key={file.path}>
            <button type="button" className={rowButton} title={file.path} onClick={() => open('changes')}>
              <FileCode2 aria-hidden className="size-4 shrink-0 text-muted-foreground" />
              <bdi dir="ltr" className="min-w-0 flex-1 truncate text-start font-mono text-xs">{file.path.split(/[\\/]/u).at(-1)}</bdi>
              <Counts added={file.added} removed={file.removed} />
            </button>
          </li>
        ))}
      </Rows>
      {pictures.length > 0 && <div className="flex flex-wrap gap-2 px-3 py-2.5">
        {pictures.slice(-SHOWN).map(picture => (
          <ImageZoom key={picture.id} src={attachmentUrl(picture.threadId, picture.id)} alt={picture.name ?? tr('panels.attachedImage')} loading="lazy"
            className="size-16 rounded-lg border border-border object-cover" />
        ))}
      </div>}
      {(mockups.length > SHOWN || files.length > SHOWN) && <Quiet>{tr('panels.showingTheNewest', { SHOWN })}</Quiet>}
      {count === 0 && !list.isPending && !list.isError && <Quiet>{tr('panels.noFilesOrDesignsYet')}</Quiet>}
    </Section>
  )
}
