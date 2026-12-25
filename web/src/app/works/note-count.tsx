// One job: how many notes on its lines wait for a work's agent, of all its files or of one.

import { useMessages } from '@/i18n'
import { useLineNotes } from './line-notes'
import { notesMessages } from './notes-messages'

export function NoteCount({ workId, path }: { workId: string; path?: string }) {
  const t = useMessages(notesMessages)
  const n = useLineNotes(workId).filter(note => path === undefined || note.path === path).length
  return n === 0 ? null : <span className="text-xs font-normal text-accent-line">{' '}{t('count', { n })}</span>
}
