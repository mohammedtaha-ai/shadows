// One job: the files this conversation edited, each opening to its edits.
import { ChevronRight, FileCode2 } from 'lucide-react'
import type { DiffHunk } from '@/api/threads'
import { OpenFileButton } from '../file-path'
import { firstChange } from '../first-change'
import { useFileOpener } from '../open-file'
import { ToolDiff } from './tool-diff'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'

export interface FileEdits { readonly path: string; readonly added: number; readonly removed: number; readonly diff: readonly DiffHunk[] }

export function SessionEdits({ edits }: { edits: readonly FileEdits[] }) {
  const t = useMessages(conversationMessages)
  const fileAt = useFileOpener()
  if (edits.length === 0) return <p className="text-sm text-muted-foreground">{t('noEdits')}</p>
  return (
    <ul className="space-y-1.5">
      {edits.map(file => <li key={file.path} className="flex items-start gap-1">
        <details className="group min-w-0 flex-1 rounded-lg border border-border/70 [&_[data-diff-frame]]:ms-0">
          <summary className="flex cursor-default list-none items-center gap-2 rounded-lg px-2.5 py-2 hover:bg-muted [&::-webkit-details-marker]:hidden">
            <ChevronRight aria-hidden className="size-3.5 shrink-0 text-faint-foreground transition-transform group-open:rotate-90 rtl:-scale-x-100 rtl:group-open:scale-x-100" />
            <FileCode2 aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            <bdi dir="ltr" className="min-w-0 flex-1 truncate font-mono text-xs" title={file.path}>{fileAt(file.path)?.path ?? file.path}</bdi>
            <bdi dir="ltr" className="font-mono text-xs text-success">+{file.added}</bdi>
            <bdi dir="ltr" className="font-mono text-xs text-destructive-foreground">−{file.removed}</bdi>
          </summary>
          <div className="px-2 pb-2"><ToolDiff diff={file.diff} /></div>
        </details>
        <OpenFileButton path={file.path} line={firstChange(file.diff)} className="mt-1.5" />
      </li>)}
    </ul>
  )
}
