// One job: why a work that waits in separate files does so although something else was chosen.

import { useQuery } from '@tanstack/react-query'
import { type AttemptMode, type ModeSource, workModesQuery } from '@/api/work-modes'
import type { Work } from '@/api/works'
import type { Where } from './where-words'

/** Its attempt keeps the mode it began in and not why, so this is read from what counts now, while the work still waits. */
export function useStricterNow(work: Pick<Work, 'project_id' | 'owner' | 'state'>, mode: AttemptMode | undefined, from: ModeSource | null | undefined): Where['stricter'] {
  const asked = mode === 'isolated' && (from === 'project' || from === 'role') && work.owner.kind === 'task' && (work.state === 'open' || work.state === 'ready')
  const modes = useQuery({ ...workModesQuery(work.project_id), enabled: asked })
  const now = modes.data?.roles.find(role => role.role === 'executor')?.in_force ?? modes.data?.in_force
  return asked && now?.mode === 'isolated' ? now.stricter_because : null
}
