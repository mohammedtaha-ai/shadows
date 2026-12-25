// One job: saying where work goes on without something that waits for the person's answer, with the way to it.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Hand } from 'lucide-react'
import { environmentQuery } from '@/api/environment'
import { gitWaits, repositorySettingsQuery, settingsWait } from '@/api/repository-settings'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { waitsMessages } from './waits-messages'

const line = 'flex flex-wrap items-baseline gap-x-2 gap-y-1 px-4 py-2 text-xs text-secondary-foreground sm:px-6'

/** In a conversation whose session opened without the settings its folder carries. Nothing once they were refused. */
export function SettingsWithheld({ projectId }: { projectId: string }) {
  const { data, isError } = useQuery(repositorySettingsQuery(projectId))
  // The session itself says they were kept out, so a failed read hides nothing.
  return (data === undefined ? isError : settingsWait(data)) ? <SettingsLine projectId={projectId} say="withheld" /> : null
}

/** On a task: what its next run goes without, and what stops it. `claude` when Claude Code runs it. */
export function TaskWaits({ projectId, claude }: { projectId: string; claude: boolean }) {
  const t = useMessages(waitsMessages)
  const settings = useQuery(repositorySettingsQuery(projectId))
  const environment = useQuery(environmentQuery(projectId))
  return <>
    {settings.data !== undefined && gitWaits(settings.data) && <SettingsLine projectId={projectId} say={settings.data.git.refused ? 'gitRefused' : 'git'} />}
    {environment.data?.setup_waits !== undefined && (
      <p className={line}><Hand aria-hidden className="size-3.5 shrink-0 self-center text-warning" /><span>{t('setup')}</span>
        <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'environment' }}
          className="font-medium text-accent-line hover:underline">{t('read')}</Link></p>
    )}
    {claude && settings.data !== undefined && settingsWait(settings.data) && <SettingsLine projectId={projectId} say="ask" />}
    <ReadLine className="px-4 sm:px-6" read={environment} unread={t('setupUnread')} />
    <ReadLine className="px-4 sm:px-6" read={settings} unread={t('settingsUnread')} />
  </>
}

function SettingsLine({ projectId, say }: { projectId: string; say: 'withheld' | 'ask' | 'git' | 'gitRefused' }) {
  const t = useMessages(waitsMessages)
  return (
    <p className={line}><Hand aria-hidden className="size-3.5 shrink-0 self-center text-warning" /><span>{t(say)}</span>
      <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'permissions' }}
        className="font-medium text-accent-line hover:underline">{t('look')}</Link></p>
  )
}
