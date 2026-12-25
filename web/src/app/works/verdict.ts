// One job: the one sentence a work's page opens with: whether its result may come in, or where it stands instead.

import type { Work } from '@/api/works'
import type { Claim } from './evidence'

export type Verdict =
  | 'opening' | 'working' | 'yours' | 'stopped' | 'unsettled' | 'applying' | 'applied' | 'undone' | 'rejected' | 'deleted'
  /** What its checks say is being read, or could not be read. */
  | 'reading' | 'unread'
  /** Nothing was agreed that a check could prove: the files are what there is to judge by. */
  | 'files_only'
  | 'failed' | 'checking' | 'unproven' | 'partly' | 'beyond' | 'beyond_unread' | 'proven'
  /** In the person's files by their word over its checks. */
  | 'applied_over'
  /** Its checks run, or did not pass, on its files together with the person's. */
  | 'checking_together' | 'not_together'
  /** From a newer Core than this page. */
  | 'unknown'

/** `beyond`: whether its agent changed something nobody agreed on, or that this could not be read. */
export type Proofs = 'reading' | 'unread' | 'none' | { claims: readonly Claim[]; beyond: boolean | 'unread' }

/** What the work's own folder has come to, as its task's newest attempt says. `stands`: a later try ended without a
 * result, and the one from before it is still there. */
export type Came = 'going' | 'result' | 'stands' | 'stopped' | 'reading' | 'unread'

/** Whether there is a result to judge. */
export const hasResult = (came: Came): boolean => came === 'result' || came === 'stands'

export function verdictOf(work: Pick<Work, 'state' | 'reason' | 'applied_commit' | 'accepted_over' | 'taken_over_at'> & Partial<Pick<Work, 'brought_in'>>, proofs: Proofs, came: Came = 'going'): Verdict {
  const inside = work.accepted_over == null ? 'applied' : 'applied_over'
  switch (work.state) {
    case 'open':
      if (work.taken_over_at !== null) return 'yours'
      if (came === 'result' || came === 'stands') break
      if (came === 'stopped' && work.brought_in?.settled === false) return 'unsettled'
      return came === 'going' ? 'working' : came
    case 'applied': return inside
    case 'deleted': return work.applied_commit === null ? 'deleted' : inside
    case 'opening': case 'applying': case 'undone': case 'rejected': return work.state
    case 'ready': break
    default: return 'unknown'
  }
  if (work.reason?.kind === 'checking') return 'checking_together'
  const alone = proofsVerdict(proofs)
  // What it proved on its own files says nothing against what happened on the person's.
  return work.reason?.kind === 'checks_not_passed' && (alone === 'proven' || alone.startsWith('beyond')) ? 'not_together' : alone
}

function proofsVerdict(proofs: Proofs): Verdict {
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
