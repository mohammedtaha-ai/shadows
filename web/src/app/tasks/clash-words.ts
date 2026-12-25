// One job: why a saved file cannot go back, as the page says it.

import type { SetAside } from '@/api/runs'

export const CLASH_KEYS = {
  changed: 'clashChanged', committed: 'clashCommitted', outside_writes: 'clashOutside',
} as const satisfies Record<SetAside['clash'][number]['why'], string>
