// One job: choosing what to be told of outside the window, and saying why the browser does not.
import { type ReactNode, useId, useState } from 'react'
import { useMessages } from '@/i18n'
import { choose, useNewsChoice } from './choice'
import { changeLedger } from './ledger-store'
import { newsMessages } from './messages'
import { askBrowser, useReach } from './reach'

const KINDS = [
  { id: 'needs', about: 'needsAbout' }, { id: 'stops', about: 'stopsAbout' }, { id: 'ready', about: 'readyAbout' },
] as const

export function NotificationsSection() {
  const t = useMessages(newsMessages)
  const choice = useNewsChoice()
  const reach = useReach()
  const [asked, setAsked] = useState<'asking' | 'unanswered' | null>(null)
  const on = choice.on && reach === 'allowed'

  const turnOn = async () => {
    setAsked('asking')
    const answer = await askBrowser()
    setAsked(answer === 'unasked' ? 'unanswered' : null)
    if (answer !== 'allowed') return
    // What stands now is seen here: only what comes after is news.
    await changeLedger(() => ({ ledger: undefined }))
    choose({ on: true, broken: false })
  }
  const problem = reach === 'desktop' || reach === 'missing' || reach === 'blocked' ? t(reach)
    : asked !== null ? t(asked)
    : choice.broken ? t('broken') : null

  return (
    <div className="space-y-6">
      <p className="text-sm text-muted-foreground">{t('about')}</p>
      <div className="space-y-2">
        <Choice name={t('show')} checked={on} disabled={asked === 'asking' || (reach !== 'allowed' && reach !== 'unasked')}
          onChange={next => { if (next) void turnOn(); else choose({ on: false }) }} />
        <p role="status" className="text-sm text-warning empty:hidden">{problem}</p>
      </div>
      {on && <>
        <Group title={t('tellWhen')}>
          {KINDS.map(({ id, about }) => <Choice key={id} name={t(id)} about={t(about)} checked={choice[id]} onChange={next => choose({ [id]: next })} />)}
        </Group>
        <Group title={t('privacy')}>
          <Choice name={t('titles')} about={t('titlesAbout')} checked={choice.titles} onChange={titles => choose({ titles })} />
        </Group>
        <p className="text-xs text-muted-foreground">{t('heldBack')}</p>
      </>}
    </div>
  )
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  const id = useId()
  return (
    <section aria-labelledby={id} className="space-y-3">
      <h3 id={id} className="text-sm font-medium">{title}</h3>
      {children}
    </section>
  )
}

function Choice({ name, about, checked, disabled, onChange }: {
  name: string; about?: string; checked: boolean; disabled?: boolean; onChange: (next: boolean) => void
}) {
  const id = useId()
  return (
    <div className="surface-panel space-y-1 rounded-lg p-3">
      <label className="flex items-center justify-between gap-3 text-sm">
        <span>{name}</span>
        <input type="checkbox" role="switch" aria-label={name} aria-describedby={about === undefined ? undefined : id}
          checked={checked} disabled={disabled} onChange={event => onChange(event.target.checked)} />
      </label>
      {about !== undefined && <p id={id} className="text-xs text-muted-foreground">{about}</p>}
    </div>
  )
}
