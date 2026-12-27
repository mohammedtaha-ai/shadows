// One job: the page of taking in the project: the offer, the reading, the report and what follows.
import { tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { useParams } from '@tanstack/react-router'
import { intakeQuery } from '@/api/intake'
import { projectsQuery } from '@/api/projects'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { Nothing } from '../home/section'
import { ProjectPageFrame } from '../project/page-frame'
import { IntakeOffer } from './offer'
import { Reading } from './reading'
import { Report } from './report'

export function IntakePage() {
  const { projectId } = useParams({ from: '/projects/$projectId/intake' })
  const project = useQuery(projectsQuery).data?.find(entry => entry.id === projectId)
  const intake = useQuery(intakeQuery(projectId))
  const view = intake.data
  return (
    <ProjectPageFrame projectId={projectId} page="intake">
      {intake.error !== null && <ErrorLine error={intake.error} onRetry={() => void intake.refetch()} />}
      {intake.isPending && <SkeletonContent label={tr('intake.lookingAtTheProject')} layout="detail" />}
      {view !== undefined && project !== undefined && (
        view.report !== null ? <Report key={projectId} project={project} view={view} report={view.report} />
        : view.state === 'reading' || view.state === 'stopped' || view.state === 'report' ? <Reading projectId={projectId} view={view} />
        : view.state === 'offered' || view.state === 'skipped' ? <IntakeOffer key={projectId} projectId={projectId} view={view} />
        : view.state === 'indexing' ? <SkeletonContent label={tr('intake.listingTheProjectsFiles')} layout="detail" />
        : <Nothing>{tr('intake.thereIsNothingToReadHereShadows')}</Nothing>
      )}
    </ProjectPageFrame>
  )
}
