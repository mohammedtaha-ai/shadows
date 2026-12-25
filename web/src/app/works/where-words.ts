// One job: where an agent writes, in the words every page uses for it.

import type { AttemptMode, EffectiveMode, ModeSource } from '@/api/work-modes'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { whereMessages } from './where-messages'

export interface Where {
  mode: AttemptMode
  /** Null for an attempt from before a source was recorded; it wrote in the person's folder. */
  from: ModeSource | null
  /** The permission it writes under, while that is known. */
  grant?: { ends_at: string | null } | null
  stricter?: EffectiveMode['stricter_because']
}

/** The mode alone, in words; never a bare "separate" for anything but the files. */
export function useWhereWords(): (where: Pick<Where, 'mode' | 'from' | 'grant'>) => string {
  const t = useMessages(whereMessages)
  const moment = useMoment()
  return ({ mode, from, grant }) => {
    if (mode !== 'direct') return t(mode)
    if (from === null) return t('direct')
    if (grant == null) return t('directGiven')
    return grant.ends_at === null ? t('directWithWork') : t('directUntil', { time: moment(grant.ends_at) })
  }
}
