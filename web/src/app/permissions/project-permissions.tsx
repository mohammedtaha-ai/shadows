// One job: what one project may do without asking: what waits for the person's answer first, then what they allowed.
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { environmentQuery } from '@/api/environment'
import { WaitingSetup } from '@/app/environment'
import { buttonVariants } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { LastingPermissions } from './lasting'
import { projectPermissionsMessages } from './messages'
import { RepositoryPermissions } from './repository'

export function ProjectPermissions({ projectId }: { projectId: string }) {
  const t = useMessages(projectPermissionsMessages)
  const environment = useQuery(environmentQuery(projectId))
  return (
    <div className="space-y-8 pb-16">
      {environment.error !== null && <div className="space-y-1">
        <p className="text-sm">{t('setupUnread')}</p>
        <ErrorLine error={environment.error} onRetry={environment.isFetching ? undefined : () => void environment.refetch()} />
      </div>}
      <WaitingSetup projectId={projectId} change={
        <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'environment' }}
          className={buttonVariants({ variant: 'outline', size: 'sm' })}>{t('changeSetup')}</Link>
      } />
      <RepositoryPermissions projectId={projectId} />
      <section aria-labelledby="allowed-here" className="space-y-3">
        <h2 id="allowed-here" className="text-sm font-semibold">{t('allowed')}</h2>
        <LastingPermissions projectId={projectId} />
      </section>
    </div>
  )
}
