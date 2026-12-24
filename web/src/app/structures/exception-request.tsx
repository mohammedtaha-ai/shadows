// One job: an exception an agent asks for, answered by the person: where, what it would use, why.
import { answerException, structureKeys, type StructureException } from '@/api/structures'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { layerName } from './layout'
import { useCommand } from './use-command'

export function ExceptionRequest({ projectId, exception }: { projectId: string; exception: StructureException }) {
  const answer = useCommand((command_id, value: { grant: boolean }) => answerException(projectId, exception.id, { command_id, ...value }),
    structureKeys.project(projectId))
  return <li className="space-y-2 px-4 py-3 text-sm">
    <p className="break-all font-mono text-xs"><bdi dir="auto">{exception.path}</bdi></p>
    <p>asks to use <bdi className="font-semibold">{layerName(exception.to_layer)}</bdi></p>
    <p dir="auto" className="text-muted-foreground">{exception.reason}</p>
    <div className="flex flex-wrap items-center gap-2">
      <Button size="sm" disabled={answer.isPending} onClick={() => answer.mutate({ grant: true })}>Allow</Button>
      <Button size="sm" variant="outline" disabled={answer.isPending} onClick={() => answer.mutate({ grant: false })}>Refuse</Button>
      <span className="text-xs text-faint-foreground">Asked by <bdi>{exception.asked_by}</bdi></span>
    </div>
    {answer.error && <ErrorLine error={answer.error} />}
  </li>
}
