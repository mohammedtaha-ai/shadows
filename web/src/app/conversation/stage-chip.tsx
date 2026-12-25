import { useQuery } from '@tanstack/react-query'
import { stageQuery } from '@/api/design'
import { projectsQuery } from '@/api/projects'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { useSettingNames } from '@/app/setting-names'

export function StageChip({ projectId }: { projectId: string }) {
  const names = useSettingNames()
  const t = useMessages(conversationMessages)
  const assistant = useQuery(projectsQuery).data?.find((p) => p.id === projectId)?.assistant
  const stage = useQuery({ ...stageQuery(projectId), enabled: assistant !== true })
  if (assistant === true) return null
  if (stage.isPending || stage.isError || stage.data === undefined) return null
  // Nothing is written of the vision, so there is no stage to go on from: the box is where it starts.
  if (stage.data.stage === 'idea') return null
  return <p className="text-xs text-muted-foreground">
    {t('stageLine', { stage: names.name('stage', stage.data.stage) })}{stage.data.missing.length > 0 && <> · {t('missing')} <bdi dir="auto">{names.lacking(stage.data.missing)}</bdi></>}
  </p>
}
