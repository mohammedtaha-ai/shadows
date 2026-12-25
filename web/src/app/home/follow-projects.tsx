// One job: following every project's events while a page shows how they all stand.
import { useQuery } from '@tanstack/react-query'
import { projectsQuery } from '@/api/projects'
import { useProjectEvents } from '@/stream'

/** AYLUL's hidden project is followed too: its agents ask and stop like any other. */
export function FollowProjects() {
  // It draws none of them, so it asks for the list only where nothing else has.
  const { data } = useQuery({ ...projectsQuery, refetchOnMount: false })
  return data?.map(project => <Follow key={project.id} projectId={project.id} />)
}

function Follow({ projectId }: { projectId: string }) {
  useProjectEvents(projectId)
  return null
}
