// One job: one open file of a project: what the disk holds, what the person typed over it, and the save
// that makes them one.
//
// Nothing here writes over a file the person did not see: a save names the file it was typed over, and
// Core refuses it when the disk holds another. What Core shows then is what `clash` says.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef } from 'react'
import { invalidateFolder, keepProjectFile, projectFileQuery, refreshCodeFiles, saveProjectFile, type ProjectFile } from '@/api/code'
import { attemptFor } from '@/api/command-id'
import { uncertain } from '@/api/error'
import { changeFileEdit, fileEdit, useFileEdit } from '../kept-edits'

/** What stands on the disk in place of the file the text was typed over. */
export type Clash =
  | { readonly kind: 'changed'; readonly text: string }
  | { readonly kind: 'gone' }
  | { readonly kind: 'other' }

/** The text of a save whose answer never came, by file. Found on the disk later, it is no one else's. */
const unheard = new Map<string, string>()

function clashOf(file: ProjectFile | undefined, base: string | null): Clash | null {
  if (file === undefined) return null
  if (file.state === 'text') return file.hash === base ? null : { kind: 'changed', text: file.text }
  if (file.state === 'missing') return base === null ? null : { kind: 'gone' }
  return { kind: 'other' }
}

export function useProjectFile(projectId: string, asked: string, onClash: () => void) {
  const cache = useQueryClient()
  const read = useQuery(projectFileQuery(projectId, asked))
  const file = read.data
  // The disk's own spelling, so one file has one record however its path was written.
  const path = file?.path ?? asked
  const { edit, aside, kept } = useFileEdit(projectId, path)
  const place = JSON.stringify([projectId, path])
  const busy = useRef(false)
  const change = useCallback((next: Parameters<typeof changeFileEdit>[2]) => changeFileEdit(projectId, path, next), [projectId, path])

  const save = useMutation({
    mutationFn: async ({ text, base, commandId }: { text: string; base: string | null; commandId: string }) => {
      try {
        const outcome = await saveProjectFile(projectId, { path, base, text }, commandId)
        if (outcome.outcome === 'changed') await keepProjectFile(cache, projectId, asked, outcome.current)
        else if (outcome.outcome === 'saved') {
          const before = cache.getQueryData(projectFileQuery(projectId, asked).queryKey)
          const written = before?.state === 'text' ? before : { bom: false, line_endings: 'lf' as const, read_only: false }
          await keepProjectFile(cache, projectId, asked, {
            ...written, path, state: 'text', text, hash: outcome.hash, final_newline: text.endsWith('\n'), size: new Blob([text]).size,
          })
        }
        const now = fileEdit(projectId, path).edit
        if (outcome.outcome === 'saved') {
          unheard.delete(place)
          // Words typed while it was being saved are over the file as saved.
          if (now?.text === text) change({ edit: null })
          else if (now !== null) change({ edit: { ...now, base: outcome.hash, save: null } })
          invalidateFolder(cache, projectId)
          if (base === null) void refreshCodeFiles(cache, projectId).catch(() => {})
        } else if (now !== null) change({ edit: { ...now, save: null } })
        return outcome
      } catch (error) {
        if (uncertain(error)) unheard.set(place, text)
        throw error
      } finally { busy.current = false }
    },
  })

  useEffect(() => {
    if (edit === null || file?.state !== 'text') return
    if (file.text === edit.text) change({ edit: null })
    else if (file.hash !== edit.base && unheard.get(place) === file.text) change({ edit: { ...edit, base: file.hash } })
  }, [edit, file, place, change])

  const onDisk = file?.state === 'text' ? file : null
  const send = (base: string | null) => {
    const now = fileEdit(projectId, path).edit
    if (busy.current || now === null) return
    busy.current = true
    const attempt = attemptFor(now.save, { path, base })
    change({ edit: { ...now, save: attempt } })
    save.mutate({ text: now.text, base, commandId: attempt.commandId }, {
      onSuccess: outcome => { if (outcome.outcome === 'changed') onClash() },
    })
  }

  return {
    read, file, path, edit, aside, kept, save,
    clash: edit === null ? null : clashOf(file, edit.base),
    /** The text on the page: the person's, or the disk's; null when there is none to show. */
    text: edit?.text ?? onDisk?.text ?? null,
    type: (text: string) => {
      if (onDisk !== null && text === onDisk.text && (edit === null || edit.base === onDisk.hash)) change({ edit: null })
      else change({ edit: { text, base: edit === null ? onDisk?.hash ?? null : edit.base, save: null } })
    },
    make: () => change({ edit: { text: '', base: null, save: null } }),
    /** Saves over the file the text was typed over, and over no other. */
    press: () => { if (edit !== null) send(edit.base) },
    /** Saves over what the disk was seen to hold instead. */
    putOver: () => send(onDisk?.hash ?? null),
    /** Shows the disk's text, and keeps the person's until they drop it. */
    setAside: () => { if (edit !== null) change({ edit: null, aside: [...aside, edit.text] }) },
    bringBack: () => {
      const text = aside.at(-1)
      if (text === undefined) return
      change({ edit: { text, base: onDisk?.hash ?? null, save: null }, aside: [...aside.slice(0, -1), ...edit === null ? [] : [edit.text]] })
    },
    dropAside: () => change({ aside: aside.slice(0, -1) }),
  }
}
