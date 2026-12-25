// One job: the page at `/` — a new session on the project last worked in, over what needs the person now.

import { lazy, Suspense, useMemo } from 'react'
import { useCurrentProject } from '@/app/sidebar'
import { useMessages } from '@/i18n'
import { StartLists } from './home/start-lists'
import { useStartRaised } from './home/start-place'
import { homeMessages } from './home-messages'
import { ProjectsGate } from './projects-gate'
import { sharedMessages } from './shared-messages'
import { StartBelow } from './start-below'
import { StartScreen } from './start-screen'

// Not the router's `lazyRouteComponent`: that one is for a route, which preloads
// it; suspending on it here makes React warn that `use()` was skipped.
const HomeDraft = lazy(async () => ({ default: (await import('./conversation/draft')).HomeDraft }))

export function StartPage() {
  const current = useCurrentProject()
  const raised = useStartRaised()
  const below = useMemo(() => ({ lists: <StartLists />, raised }), [raised])
  return (
    <StartBelow value={below}>
      <ProjectsGate pending={<Waiting />}>{([first]) => (
        <Suspense fallback={<Waiting />}><HomeDraft projectId={current?.id ?? first!.id} /></Suspense>
      )}</ProjectsGate>
    </StartBelow>
  )
}

/** The start screen as it will stand, its box still empty, so nothing moves when it fills. */
function Waiting() {
  const t = useMessages(sharedMessages)
  const label = useMessages(homeMessages)('loading')
  return (
    <StartScreen title={t('newSession')}>
      <div role="status" aria-label={label} aria-busy="true" className="px-4">
        <div className="surface-glow mx-auto h-26.25 max-w-2xl rounded-xl" />
      </div>
    </StartScreen>
  )
}
