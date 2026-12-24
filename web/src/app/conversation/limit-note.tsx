// One job: saying that a usage limit stopped the latest turn, and how to go on without waiting.
import type { ReactNode } from 'react'
import type { Operation } from '@/api/threads'

type Cut = NonNullable<Operation['limit']>

/** When the limit may lift, in the reader's own time; an estimate says so. */
function until(cut: Cut): string {
  if (cut.resets_at === null) return ''
  const at = new Date(cut.resets_at * 1000)
  const near = at.getTime() - Date.now() < 86_400_000
  const text = at.toLocaleString(undefined, near
    ? { hour: 'numeric', minute: '2-digit' }
    : { weekday: 'short', day: 'numeric', month: 'short', hour: 'numeric', minute: '2-digit' })
  return ` It lifts ${cut.reported ? 'at' : 'around'} ${text}.`
}

export function LimitNote({ cut, whose, children }: {
  cut: Cut
  /** Whose limit: "your Claude Code account" or a provider's name. */
  whose: string
  children?: ReactNode
}) {
  return (
    <div role="status" className="flex flex-wrap items-center gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs">
      <span className="min-w-0 flex-1">The usage limit of {whose} stopped this turn.{until(cut)}</span>
      {children}
    </div>
  )
}
