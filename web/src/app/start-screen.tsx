// One job: the frame of a new session — its bar, the stars and the greeting
// over the place its message box takes.

import { cn } from 'cn'
import { Snowflake } from 'lucide-react'
import { type ReactNode, useContext } from 'react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { Greeting } from './greeting'
import { TopBarContent } from './shell/top-bar'
import { sharedMessages } from './shared-messages'
import { StartBelow } from './start-below'
import { Starfield } from './starfield'
import { storedFlag } from './stored-flag'

const stars = storedFlag('shadows.stars', true)

/** The greeting hangs a fixed share down the page, so how much stands under the
 * box never moves it; a short window scrolls. Where rows are to be read under the
 * box it hangs near the top, so they are in the first view with it. */
export function StartScreen({ title, status, above, children }: {
  title: ReactNode
  /** Beside the title. */
  status?: ReactNode
  /** Between the bar and the page. */
  above?: ReactNode
  children: ReactNode
}) {
  const t = useMessages(sharedMessages)
  const below = useContext(StartBelow)
  const shown = stars.useValue()
  const label = shown ? t('hideStars') : t('showStars')
  return (
    <div className="flex h-full min-h-0 flex-col bg-background">
      <TopBarContent>
        <header data-conversation-header className="flex min-w-0 flex-1 items-center gap-3 text-sm text-muted-foreground">
          <h1 className="min-w-0 truncate font-normal">{title}</h1>
          {status}
          <Button variant="ghost" size="icon-sm" className="ms-auto text-foreground" aria-label={label} title={label} onClick={() => stars.set(!shown)}>
            <Snowflake aria-hidden className="size-4.5" />
          </Button>
        </header>
      </TopBarContent>
      {above}
      <div className="relative isolate flex min-h-0 flex-1">
        {shown && <Starfield />}
        <div className="flex min-w-0 flex-1 flex-col overflow-y-auto">
          <div aria-hidden data-start={below?.raised ? 'raised' : 'low'} className={cn('min-h-6 shrink-0 transition-[flex-basis] duration-200 ease-out motion-reduce:transition-none',
            below?.raised === undefined ? 'basis-[43%]' : below.raised ? 'basis-[7%]' : 'basis-[24%]')} />
          <div className="mb-5.5 shrink-0 px-4"><Greeting /></div>
          <div className="shrink-0 pb-6">{children}</div>
          {below !== null && <div className="shrink-0 pb-8">{below.lists}</div>}
        </div>
      </div>
    </div>
  )
}
