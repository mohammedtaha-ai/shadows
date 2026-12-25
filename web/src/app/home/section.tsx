import type { ReactNode } from 'react'

/** One titled block of Home or a project's Overview; `aside` sits at the end of its heading, or under
 * it where the two do not fit on one line. */
export function Section({ title, count, aside, children }: { title: string; count?: number; aside?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} className="space-y-2.5">
      <header className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
        <div className="me-auto flex min-w-0 items-center gap-2">
          <h2 className="text-sm font-semibold">{title}</h2>
          {count !== undefined && count > 0 && <span className="text-xs text-muted-foreground tabular-nums">{count}</span>}
        </div>
        {aside !== undefined && <span className="text-xs">{aside}</span>}
      </header>
      {children}
    </section>
  )
}

/** The rows of a section in one frame, divided by a line. */
export function Rows({ children }: { children: ReactNode }) {
  return <ul className="divide-y divide-border/70 overflow-hidden rounded-xl border border-border bg-card">{children}</ul>
}

/** What a section says when it holds nothing. */
export function Nothing({ children }: { children: ReactNode }) {
  return <p className="rounded-xl border border-dashed border-border px-4 py-5 text-sm text-muted-foreground">{children}</p>
}

/** A row's name, with `dir="auto"`. It is as wide as its words, so an English name in an Arabic page
 * stays beside its icon, and a long one is cut at its own end. */
export const ownLine = 'block w-fit max-w-full truncate text-sm font-medium'

/** The frame of `Rows` clips what leaves it, so the focus ring is drawn inside the row. */
export const rowClass = 'flex w-full items-center gap-3 px-4 py-3 text-start outline-none transition-colors hover:bg-muted/70 focus-visible:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset'
