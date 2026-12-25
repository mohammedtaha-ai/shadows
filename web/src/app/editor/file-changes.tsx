// One job: what changed in one file: the lines not saved yet, then what is saved and not committed.
import { useQuery } from '@tanstack/react-query'
import { fileDifferenceQuery, type FileDifference } from '@/api/code'
import type { DiffHunk } from '@/api/threads'
import { ToolDiff } from '@/app/conversation'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { SystemWords } from '../system-words'
import { lineChanges } from './line-changes'
import { editorMessages } from './messages'
import { type LineNotes, PickLines } from './pick-lines'

/** The most lines drawn of one comparison, as many as Core sends of its own. */
const DRAWN = 2_000

function firstLines(hunks: readonly DiffHunk[]): { hunks: DiffHunk[]; cut: boolean } {
  const shown: DiffHunk[] = []
  let room = DRAWN
  for (const hunk of hunks) {
    if (room === 0) return { hunks: shown, cut: true }
    shown.push({ ...hunk, lines: hunk.lines.slice(0, room) })
    if (hunk.lines.length > room) return { hunks: shown, cut: true }
    room -= hunk.lines.length
  }
  return { hunks: shown, cut: false }
}

/** Two texts line by line; `before` is what stands on the disk. */
export function TextChanges({ path, before, after }: { path: string; before: string; after: string }) {
  const t = useMessages(editorMessages)
  const all = lineChanges(path, before, after)
  if (all.length === 0) return <p className="text-sm text-muted-foreground">{t('onlyEnd')}</p>
  const { hunks, cut } = firstLines(all)
  return <Hunks hunks={hunks} cut={cut} />
}

function Hunks({ hunks, cut, notes }: { hunks: readonly DiffHunk[]; cut: boolean; notes?: LineNotes | undefined }) {
  const t = useMessages(editorMessages)
  return (
    <div className="[&_[data-diff-frame]]:ms-0 [&_[data-diff-frame]]:mt-0">
      {notes === undefined ? <ToolDiff diff={hunks} /> : <PickLines hunks={hunks} notes={notes} />}
      {cut && <p className="mt-1.5 text-xs text-muted-foreground">{t('cut')}</p>}
    </div>
  )
}

/** `unsaved` is the text on the page when it is not the disk's, whose text is `saved`. */
export function FileChanges({ projectId, path, saved, unsaved }: {
  projectId: string
  path: string
  saved: string
  unsaved: string | null
}) {
  const t = useMessages(editorMessages)
  const read = useQuery(fileDifferenceQuery(projectId, path))
  return (
    <div className="min-h-0 flex-1 space-y-5 overflow-y-auto p-3">
      {unsaved !== null && <section aria-label={t('notSavedYet')} className="space-y-2">
        <h3 className="text-xs font-semibold text-warning">{t('notSavedYet')}</h3>
        <TextChanges path={path} before={saved} after={unsaved} />
      </section>}
      <section aria-label={t('sinceCommit')} className="space-y-2">
        <h3 className="flex items-baseline justify-between gap-2 text-xs font-semibold text-muted-foreground">
          {t('sinceCommit')}
          {read.data?.state === 'changed' && <Ltr><span className="font-mono tabular-nums">
            <span className="text-success">+{read.data.added}</span> <span className="text-destructive-foreground">−{read.data.removed}</span>
          </span></Ltr>}
        </h3>
        {read.isPending ? <SkeletonContent label={t('readingDifference')} />
          : <ReadLine read={read} reading={t('readingDifference')} unread={t('unreadDifference')} />}
        {read.data !== undefined && <FileDifferenceView difference={read.data} />}
      </section>
    </div>
  )
}

/** What Core answered of one file's difference: its lines, or why there are none. `notes` stand beneath its lines. */
export function FileDifferenceView({ difference, notes }: { difference: FileDifference; notes?: LineNotes }) {
  const t = useMessages(editorMessages)
  // A new file with nothing in it has a hunk and no line; one whose permissions alone changed has neither.
  if (difference.state === 'changed') return difference.hunks.every(hunk => hunk.lines.length === 0)
    ? <p className="text-sm text-muted-foreground">{t(difference.cut ? 'cut' : 'noLine')}</p>
    : <Hunks hunks={difference.hunks} cut={difference.cut} notes={notes} />
  if (difference.state === 'unread') return <Trouble words={`${t('unreadDifference')} ${t(`git_${difference.reason}`)}`} message={difference.message} />
  if (difference.state === 'unreadable') return <Trouble words={t(`is_${difference.reason}`)} message={difference.message} />
  return <p className="text-sm text-muted-foreground">{t(`dif_${difference.state}`)}</p>
}

function Trouble({ words, message }: { words: string; message: string }) {
  return <div className="space-y-1.5"><p className="text-sm">{words}</p><SystemWords message={message} /></div>
}
