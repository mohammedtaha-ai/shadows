// One job: a project's settings for the structure it follows.

import { useQuery } from '@tanstack/react-query'
import { projectStructureQuery, structureOptionsQuery } from '@/api/structures'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { ExceptionList } from './exception-list'
import { structureMessages } from './messages'
import { StructureChoice } from './structure-choice'

export function StructureSettings({ projectId }: { projectId: string }) {
  const t = useMessages(structureMessages)
  const used = useQuery(projectStructureQuery(projectId))
  const options = useQuery(structureOptionsQuery(projectId))
  return (
    <div className="space-y-8">
      {used.isPending || options.isPending ? <SkeletonContent label={t('reading')} layout="form" /> : <>
        <ReadLine read={used} unread={t('unread')} />
        <ReadLine read={options} unread={t('optionsUnread')} />
      </>}
      {used.data !== undefined && options.data !== undefined && <StructureChoice projectId={projectId} used={used.data} options={options.data} />}
      {used.data !== undefined && <ExceptionList projectId={projectId} exceptions={used.data.exceptions} />}
    </div>
  )
}
