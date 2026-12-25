import { CircleAlert } from 'lucide-react'
import type { NativeItem } from '@/api/native-extensions'
import { ItemPicture } from './marketplace'
import { useMessages } from '@/i18n'
import { useCoreWords } from '../core-words'
import { extensionMessages } from './messages'

const AVAILABILITY: Record<NativeItem['availability'], 'needsSetup' | 'unavailable' | null> = {
  ready: null,
  setup_required: 'needsSetup',
  unknown: 'unavailable',
}

/** The pieces a package ships, as Core listed them. A piece Core could not verify stays in the list with its reason. */
export function ComponentList({ title, items, onOpen }: { title: string; items: NativeItem[]; onOpen: (key: string) => void }) {
  const t = useMessages(extensionMessages)
  const core = useCoreWords()
  if (items.length === 0) return null
  return (
    <section aria-label={title} className="space-y-1">
      <h2 className="text-base font-semibold tracking-[-0.15px]">{title}</h2>
      <ul>
        {items.map(item => {
          const problem = AVAILABILITY[item.availability]
          return (
            <li key={item.key} className="border-b border-border last:border-b-0">
              <button
                type="button"
                data-row-key={item.key}
                onClick={() => onOpen(item.key)}
                className="flex w-full min-w-0 items-start gap-3 rounded-lg px-1 py-3 text-start outline-none hover:bg-muted/40 focus-visible:ring-3 focus-visible:ring-ring/50"
              >
                <ItemPicture kind={item.kind} size="sm" />
                <span className="block min-w-0 flex-1 space-y-0.5">
                  <span dir="auto" className="block break-words text-[13px] font-semibold">{item.name}</span>
                  <span dir="auto" className="block line-clamp-2 text-xs text-muted-foreground">{item.description}</span>
                  {problem !== null && (
                    <span className="flex items-start gap-1.5 text-xs text-muted-foreground">
                      <CircleAlert aria-hidden className="mt-px size-3.5 shrink-0" />
                      <span>
                        {t(problem)}
                        {item.reason != null && <>: <span dir="auto">{core.why(item.reason)}</span></>}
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
