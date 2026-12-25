// One job: a path of the project on the page, which opens its file when pressed.

import { cn } from 'cn'
import { FileSymlink } from 'lucide-react'
import type { ReactNode } from 'react'
import { useMessages } from '@/i18n'
import { useFileOpener } from './open-file'
import { placesIn } from './places-in-text'
import { sharedMessages } from './shared-messages'

const LINK = 'rounded-sm underline decoration-current/40 underline-offset-2 outline-none hover:decoration-current focus-visible:ring-2 focus-visible:ring-ring'

/** The path, left to right always. One that no editor here may open stays text. */
export function FilePath({ path, line, className, children }: {
  path: string
  line?: number
  className?: string
  /** What is written in place of the path. */
  children?: ReactNode
}) {
  const t = useMessages(sharedMessages)
  const file = useFileOpener()(path, line)
  if (file === null) return <bdi dir="ltr" className={className}>{children ?? path}</bdi>
  const name = t('openFile', { path: file.path })
  return (
    <button type="button" dir="ltr" data-file-row={file.path} title={name} aria-label={name}
      onClick={file.open} className={cn('text-start', LINK, className)}>{children ?? path}</button>
  )
}

/** Opens the file beside a row that is pressed for something else. Draws nothing where it cannot be opened. */
export function OpenFileButton({ path, line, className }: { path: string; line?: number; className?: string }) {
  const t = useMessages(sharedMessages)
  const file = useFileOpener()(path, line)
  if (file === null) return null
  const name = t('openFile', { path: file.path })
  return (
    <button type="button" data-file-row={file.path} title={name} aria-label={name} onClick={file.open}
      className={cn('grid size-6 shrink-0 place-items-center rounded-md text-muted-foreground outline-none hover:bg-foreground/8 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring', className)}>
      <FileSymlink aria-hidden className="size-3.5 rtl:-scale-x-100" />
    </button>
  )
}

/** Links drawn in one text: the first are enough to start from, and thousands would slow the page. */
const LINKS = 200

/** Text of a tool or a check, with the places it names ready to press. */
export function TextWithPaths({ text }: { text: string }) {
  const fileAt = useFileOpener()
  const places = placesIn(text).filter(place => fileAt(place.path) !== null).slice(0, LINKS)
  const parts: ReactNode[] = []
  let end = 0
  for (const place of places) {
    parts.push(text.slice(end, place.at), <FilePath key={place.at} path={place.path} line={place.line}>{place.text}</FilePath>)
    end = place.at + place.text.length
  }
  return <>{parts}{text.slice(end)}</>
}
