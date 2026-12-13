import { CircleAlert } from 'lucide-react'
import type { NativeItem } from '@/api/native-extensions'

const AVAILABILITY: Record<NativeItem['availability'], string | null> = {
  ready: null,
  setup_required: 'Needs setup',
  unknown: 'Unavailable',
}

/** The pieces a package ships, as Core listed them. A piece Core could not verify stays in the list with its reason. */
export function ComponentList({ title, items, onOpen }: { title: string; items: NativeItem[]; onOpen: (key: string) => void }) {
  if (items.length === 0) return null
  return (
    <section aria-label={title} className="space-y-1">
      <h2 className="text-sm font-medium">{title}</h2>
      <ul>
        {items.map(item => {
          const problem = AVAILABILITY[item.availability]
          return (
            <li key={item.key} className="border-b border-border last:border-b-0">
              <button
                type="button"
                data-row-key={item.key}
                onClick={() => onOpen(item.key)}
                className="flex w-full min-w-0 items-start gap-3 rounded-lg px-1 py-3 text-left outline-none hover:bg-muted/40 focus-visible:ring-3 focus-visible:ring-ring/50"
              >
                <span aria-hidden className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-muted text-xs font-medium text-muted-foreground">
                  {[...item.name.trim()][0]?.toUpperCase() ?? '?'}
                </span>
                <span className="block min-w-0 flex-1 space-y-0.5">
                  <span dir="auto" className="block break-words text-sm font-medium">{item.name}</span>
                  <span dir="auto" className="block line-clamp-2 text-xs text-muted-foreground">{item.description}</span>
                  {problem !== null && (
                    <span className="flex items-start gap-1.5 text-xs text-muted-foreground">
                      <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0" />
                      <span>
                        {problem}
                        {item.reason != null && <>: <span dir="auto">{item.reason}</span></>}
                      </span>
                    </span>
                  )}
                </span>
              </button>
            </li>
          )
        })}
      </ul>
    </section>
  )
}
