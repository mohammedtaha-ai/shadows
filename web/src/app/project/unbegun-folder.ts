// One job: whether nothing of a project was begun while its folder already holds files.
import { useInfiniteQuery, useQuery } from '@tanstack/react-query'
import { codeFilesQuery } from '@/api/code'
import { stageQuery } from '@/api/design'
import { projectsQuery } from '@/api/projects'

/** `idea` is Core's word for a vision with no field written. Only then is the folder looked into. */
export function useUnbegunFolder(projectId: string) {
  const project = useQuery(projectsQuery).data?.find(one => one.id === projectId)
  const ours = project !== undefined && project.directory !== null && project.assistant !== true
  const stage = useQuery({ ...stageQuery(projectId), enabled: ours })
  const asked = ours && stage.data?.stage === 'idea'
  const files = useInfiniteQuery({ ...codeFilesQuery(projectId), enabled: asked })
  const first = files.data?.pages[0]
  // The first page may hold folders alone; that more follows says enough.
  const holds = asked && first !== undefined && (first.next !== null || first.entries.some(entry => entry.kind === 'file'))
  return {
    /** The folder's list, for what to say while it cannot be read. */
    files,
    holds,
    looking: asked && !holds && files.error === null && (first === undefined || first.state === 'indexing'),
  }
}
