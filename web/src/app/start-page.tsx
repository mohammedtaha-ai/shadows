// One job: the page at `/` — a new session on the project last worked in.

import { lazy, Suspense } from 'react'
import { useCurrentProject } from '@/app/sidebar'
import { useMessages } from '@/i18n'
import { homeMessages } from './home-messages'
import { ProjectsGate } from './projects-gate'
import { sharedMessages } from './shared-messages'
import { StartScreen } from './start-screen'

// Not the router's `lazyRouteComponent`: that one is for a route, which preloads
// it; suspending on it here makes React warn that `use()` was skipped.
const HomeDraft = lazy(async () => ({ default: (await import('./conversation/draft')).HomeDraft }))

export function StartPage() {
  const current = useCurrentProject()
  return (
    <ProjectsGate pending={<Waiting />}>{([first]) => (
      <Suspense fallback={<Waiting />}><HomeDraft projectId={current?.id ?? first!.id} /></Suspense>
    )}</ProjectsGate>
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
