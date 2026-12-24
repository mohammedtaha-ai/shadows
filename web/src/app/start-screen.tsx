// One job: the frame of a new session — its bar, the stars and the greeting
// over the place its message box takes.

import { Snowflake } from 'lucide-react'
import type { ReactNode, Ref } from 'react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { Greeting } from './greeting'
import { sharedMessages } from './shared-messages'
import { Starfield } from './starfield'
import { storedFlag } from './stored-flag'

const stars = storedFlag('shadows.stars', true)

/** The greeting hangs a fixed share down the page, so what loads under the box
 * never moves it; a short window scrolls. */
export function StartScreen({ title, status, actions, above, beside, asideOnly = false, rowRef, children }: {
  /** The row the page shares with its panel. */
  rowRef?: Ref<HTMLDivElement>
  title: ReactNode
  /** Beside the title. */
  status?: ReactNode
  /** At the bar's end. */
  actions?: ReactNode
  /** Between the bar and the page. */
  above?: ReactNode
  /** A panel at the page's end. */
  beside?: ReactNode
  /** A narrow window shows the panel in the page's place. */
  asideOnly?: boolean
  children: ReactNode
}) {
  const t = useMessages(sharedMessages)
  const shown = stars.useValue()
  const label = shown ? t('hideStars') : t('showStars')
  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <header data-conversation-header className="flex min-h-11.25 shrink-0 items-center gap-3 ps-4.75 pe-2.5 text-sm text-muted-foreground">
        <h1 className="min-w-0 truncate font-normal">{title}</h1>
        {status}
        <span className="ms-auto flex shrink-0 items-center gap-1.5 text-foreground">
          <Button variant="ghost" size="icon-sm" aria-label={label} title={label} onClick={() => stars.set(!shown)}>
            <Snowflake aria-hidden className="size-4.5" />
          </Button>
          {actions}
        </span>
      </header>
      {above}
      <div ref={rowRef} className="relative isolate flex min-h-0 flex-1">
        {shown && <Starfield />}
        <div hidden={asideOnly} className={asideOnly ? undefined : 'flex min-w-0 flex-1 flex-col overflow-y-auto'}>
          <div aria-hidden className="min-h-6 shrink-0 basis-[43%]" />
          <div className="mb-5.5 shrink-0 px-4"><Greeting /></div>
          <div className="shrink-0 pb-6">{children}</div>
        </div>
        {beside}
      </div>
    </div>
  )
}
