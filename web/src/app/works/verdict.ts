// One job: the one sentence a work's page opens with: whether its result may come in, or where it stands instead.

import type { Work } from '@/api/works'
import type { Claim } from './evidence'

export type Verdict =
  | 'opening' | 'working' | 'applying' | 'applied' | 'undone' | 'rejected' | 'deleted'
  /** What its checks say is being read, or could not be read. */
  | 'reading' | 'unread'
  /** Nothing was agreed that a check could prove: the files are what there is to judge by. */
  | 'files_only'
  | 'failed' | 'checking' | 'unproven' | 'partly' | 'beyond' | 'beyond_unread' | 'proven'

/** `beyond`: whether the result holds something nobody agreed on, or that this could not be read. */
export type Proofs = 'reading' | 'unread' | 'none' | { claims: readonly Claim[]; beyond: boolean | 'unread' }

export function verdictOf(work: Pick<Work, 'state' | 'applied_commit'>, proofs: Proofs): Verdict {
  switch (work.state) {
    case 'open': return 'working'
    case 'deleted': return work.applied_commit === null ? 'deleted' : 'applied'
    case 'ready': break
    default: return work.state
  }
  if (typeof proofs === 'string') return proofs === 'none' ? 'files_only' : proofs
  const { claims, beyond } = proofs
  const has = (proof: Claim['proof']) => claims.some(claim => claim.proof === proof)
  const agreed = claims.filter(claim => claim.text !== null)
  if (has('failed')) return 'failed'
  if (has('running')) return 'checking'
  if (agreed.length === 0) return 'files_only'
  if (agreed.every(claim => claim.proof !== 'proven')) return 'unproven'
  if (claims.some(claim => claim.proof !== 'proven')) return 'partly'
  return beyond === 'unread' ? 'beyond_unread' : beyond ? 'beyond' : 'proven'
}
