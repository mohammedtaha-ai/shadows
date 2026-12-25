// One job: the two ways to start in a folder that already holds work, each as words the person sends.
import { Link, useNavigate } from '@tanstack/react-router'
import { BookOpenText, type LucideIcon, PencilLine } from 'lucide-react'
import { useState } from 'react'
import { offerDraft } from '@/app/conversation'
import { messageBox } from '@/app/home'
import { Rows, Section, rowClass } from '@/app/home/section'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { firstStepsMessages } from './first-steps-messages'
import { useUnbegunFolder } from './unbegun-folder'

export function FirstSteps({ projectId }: { projectId: string }) {
  const t = useMessages(firstStepsMessages)
  const { files, holds, looking } = useUnbegunFolder(projectId)
  if (!holds) return looking ? <p role="status" className="text-xs text-muted-foreground">{t('looking')}</p>
    : files.data === undefined ? <ReadLine read={files} unread={t('unread')} narrow /> : null
  return <Ways projectId={projectId} />
}

function Ways({ projectId }: { projectId: string }) {
  const t = useMessages(firstStepsMessages)
  const navigate = useNavigate()
  const [held, setHeld] = useState(false)
  const begin = async (words: string) => {
    const placed = offerDraft(projectId, words)
    setHeld(!placed)
    if (!placed) return
    await navigate({ to: '/projects/$projectId/new', params: { projectId } })
    // Where the box was open already nothing else brings the person to it.
    const box = messageBox()
    box?.focus()
    box?.setSelectionRange(words.length, words.length)
  }
  return (
    <Section title={t('title')}>
      <p className="text-sm text-muted-foreground">{t('about')}</p>
      <Rows>
        <Way icon={BookOpenText} name={t('read')} about={t('aboutRead')} onPick={() => void begin(t('readWords'))} />
        <Way icon={PencilLine} name={t('change')} about={t('aboutChange')} onPick={() => void begin(t('changeWords'))} />
      </Rows>
      <p role="status" className="text-xs text-muted-foreground">
        {held ? <>{t('held')}{' '}
          <Link to="/projects/$projectId/new" params={{ projectId }} onClick={() => messageBox()?.focus()}
            className="rounded-sm text-foreground underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring">{t('open')}</Link>
        </> : t('unsent')}
      </p>
    </Section>
  )
}

function Way({ icon: Icon, name, about, onPick }: { icon: LucideIcon; name: string; about: string; onPick: () => void }) {
  return (
    <li>
      <button type="button" onClick={onPick} className={rowClass}>
        <Icon aria-hidden className="size-4 shrink-0 text-accent-line" />
        <span className="min-w-0 flex-1">
          <span className="block text-sm font-medium">{name}</span>
          <span className="block text-xs text-muted-foreground">{about}</span>
        </span>
      </button>
    </li>
  )
}
