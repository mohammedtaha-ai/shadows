// One job: a project's new conversation, with the first steps under its box where nothing was begun.
import { getRouteApi } from '@tanstack/react-router'
import { useEffect, useMemo } from 'react'
import { messageBox } from '@/app/home'
import { DraftRoute } from '../conversation/draft'
import { StartBelow } from '../start-below'
import { FirstSteps } from './first-steps'

const route = getRouteApi('/projects/$projectId/new')

export function NewSession() {
  const { projectId } = route.useParams()
  // A conversation about a plan, a part or a screen has begun somewhere.
  const plain = Object.values(route.useSearch()).every(value => value === undefined)
  const below = useMemo(() => plain ? { lists: <div className="mx-auto w-full max-w-176 px-4"><FirstSteps projectId={projectId} /></div> } : null,
    [plain, projectId])
  // Words may wait in the box, and the person goes on after them.
  useEffect(() => {
    const box = messageBox()
    box?.setSelectionRange(box.value.length, box.value.length)
  }, [projectId])
  return <StartBelow value={below}><DraftRoute /></StartBelow>
}
