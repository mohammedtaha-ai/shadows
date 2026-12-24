import { useMessages } from '@/i18n'
import { pagemarksMessages } from './messages'
// One job: the marks that go with the next message, above the message box.
import { X } from 'lucide-react'
import { browser } from '@/desktop'
import { markName } from './describe'
import { removeMark, usePageMarks } from './store'

export function MarkChips({ disabled }: { disabled: boolean }) {
  const t = useMessages(pagemarksMessages)
  const groups = usePageMarks()
  if (groups.length === 0) return null
  return (
    <ul aria-label={t('marksOnThePage')} className="flex flex-wrap gap-2">
      {groups.flatMap(group => group.marks.map(mark => (
        <li key={`${group.tab} ${group.url} ${mark.id}`} className="group relative">
          <button type="button" disabled={disabled || !group.live} title={mark.comment || markName(mark)}
            onClick={() => { void browser.changeMarks(group.tab, { kind: 'edit', id: mark.id }).catch(() => {}) }}
            className="flex max-w-56 items-center gap-2.5 rounded-xl border border-border bg-card py-1.5 ps-1.5 pe-3 text-start shadow-2xs outline-none enabled:hover:bg-accent focus-visible:ring-3 focus-visible:ring-ring/50">
            <span className="grid h-9 w-8 shrink-0 place-items-center rounded-lg bg-accent-softer">
              <span className="grid size-5 place-items-center rounded-full rounded-br-xs bg-accent-line text-[0.7rem] font-semibold text-primary-foreground tabular-nums">{mark.id}</span>
            </span>
            <span className="min-w-0">
              <bdi className="block truncate text-xs font-medium">{mark.comment || t('noComment')}</bdi>
              <bdi className="block truncate text-[0.7rem] text-muted-foreground">{markName(mark)}</bdi>
            </span>
          </button>
          <button type="button" disabled={disabled} aria-label={t('removeMarkId', { id: mark.id })} onClick={() => removeMark(group, mark.id)}
            className="absolute -end-1.5 -top-1.5 grid size-5 place-items-center rounded-full bg-foreground text-background opacity-0 outline-none group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:ring-3 focus-visible:ring-ring/50">
            <X aria-hidden className="size-3" />
          </button>
        </li>
      )))}
    </ul>
  )
}
