// One job: a state's colour beside the words that name it.

import type { GalaxyState } from '@/api/galaxy'

export function StateDot({ state, className = 'size-2' }: { state: GalaxyState; className?: string }) {
  return <span aria-hidden className={`inline-block shrink-0 rounded-full ${className}`} style={{ background: `var(--galaxy-${state})` }} />
}
