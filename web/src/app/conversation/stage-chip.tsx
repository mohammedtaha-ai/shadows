import { Rich, tr, word } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { stageQuery } from '@/api/design'
import { projectsQuery } from '@/api/projects'

export function StageChip({ projectId }: { projectId: string }) {
  const assistant = useQuery(projectsQuery).data?.find((p) => p.id === projectId)?.assistant
  const stage = useQuery({ ...stageQuery(projectId), enabled: assistant !== true })
  if (assistant === true) return null
  if (stage.isPending || stage.isError || stage.data === undefined) return null
  return <p className="text-xs text-muted-foreground">
    {tr('conversation.stage2', { stage: word(stage.data.stage) })}{stage.data.missing.length > 0 && <> <Rich text="conversation.missing" values={{ missing: stage.data.missing.join(', ') }} parts={{ bdi: <bdi dir="auto" /> }} /></>}
  </p>
}
