// One job: taking a work in from a place that has already shown its files: one press, and the dialog only where there is more to say than that.

import { type RefObject, useEffect, useRef } from 'react'
import type { Work } from '@/api/works'
import { Button } from '@/components/ui/button'
import { AcceptDialog } from './accept-dialog'
import { projectPath } from './project-path'
import { useAccept } from './use-accept'

/** Core names a file outside the project's folder from the top of the repository, begun with `/`. */
const sameFiles = (seen: readonly string[], coming: readonly string[]) => {
  const known = new Set(seen.map(path => path.replace(/^\//, '')))
  return known.size === coming.length && coming.every(path => known.has(path))
}

export function TakeIn({ work, seen, label, busy, home }: {
  work: Work
  /** The files the person has just been shown, as the project names them; null shows them once more before the last press. */
  seen: readonly string[] | null
  label: string
  /** What the button says while the files come in. */
  busy: string
  home: RefObject<HTMLElement | null>
}) {
  const accept = useAccept(work)
  const { offer } = accept
  const ready = offer?.kind === 'ready' ? offer.prepared : null
  /** What comes in is what they have seen and nothing else, and nothing speaks against it. */
  const plain = seen !== null && ready !== null && accept.over === null && !accept.again && ready.takes.length === 1
    && sameFiles(seen, ready.files.map(file => projectPath(work.prefix, file.path)))
  const pressed = useRef(false)
  useEffect(() => {
    if (!plain || !pressed.current) return
    pressed.current = false
    accept.confirm()
  })
  const quiet = seen !== null && accept.open && accept.refused === null && (accept.preparing || plain)
  return (
    <>
      <Button type="button" size="sm" disabled={quiet} onClick={() => { pressed.current = true; accept.start() }}>{quiet ? busy : label}</Button>
      <AcceptDialog work={work} marked={false} accept={quiet ? { ...accept, open: false } : accept} checked="none" home={home} onSendBack={() => {}} />
    </>
  )
}
