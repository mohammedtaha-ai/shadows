// One job: what a path is when it is not a text to edit, and what the person can do about it.
import { FileLock2, FileQuestion, FileX2, FolderOpen, KeyRound } from 'lucide-react'
import type { ProjectFile } from '@/api/code'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { Sentence } from '../sentence'
import { SystemWords } from '../system-words'
import { editorMessages } from './messages'

type NotText = Exclude<ProjectFile, { state: 'text' }>
const ICONS = {
  binary: FileQuestion, other_encoding: FileQuestion, too_large: FileQuestion, holds_secrets: KeyRound,
  folder: FolderOpen, missing: FileX2, unreadable: FileLock2,
} as const satisfies Record<NotText['state'], unknown>

/** `1.4 MB`: enough places that a size just past a limit does not read as the limit. */
function sizeWords(bytes: number): string {
  const [size, unit] = bytes < 1024 ? [bytes, 'B'] : bytes < 1024 * 1024 ? [bytes / 1024, 'KB'] : [bytes / 1024 / 1024, 'MB']
  return `${size.toLocaleString('en', { maximumFractionDigits: 2 })} ${unit}`
}

export function WhatStandsThere({ file, onMake, onFolder, onRetry }: {
  file: NotText
  onMake: () => void
  onFolder: () => void
  onRetry: () => void
}) {
  const t = useMessages(editorMessages)
  const Icon = ICONS[file.state]
  return (
    <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 overflow-y-auto p-6 text-center">
      <span className="grid size-11 shrink-0 place-items-center rounded-2xl bg-accent text-accent-foreground"><Icon aria-hidden className="size-5" /></span>
      <div className="max-w-sm space-y-1.5 text-sm">
        <p>{t(file.state === 'unreadable' ? `is_${file.reason}` : `is_${file.state}`)}</p>
        {file.state === 'too_large' && <p className="text-muted-foreground"><Sentence text={t('sizes')} values={{ size: sizeWords(file.size), limit: sizeWords(file.limit) }} /></p>}
        {file.state !== 'missing' && file.state !== 'folder' && <p className="text-xs text-muted-foreground">{t('ownEditor')}</p>}
        {file.state === 'unreadable' && <SystemWords message={file.message} />}
      </div>
      {file.state === 'missing' && <Button variant="outline" size="sm" onClick={onMake}>{t('makeIt')}</Button>}
      {file.state === 'folder' && <Button variant="outline" size="sm" onClick={onFolder}>{t('showFolder')}</Button>}
      {file.state === 'unreadable' && <Button variant="outline" size="sm" onClick={onRetry}>{t('tryAgain')}</Button>}
    </div>
  )
}
