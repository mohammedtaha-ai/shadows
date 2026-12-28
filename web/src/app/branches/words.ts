// One job: what each state of a plan's branch is called, and what merging it will do.
import { tr } from '@/i18n'
import type { Branch } from '@/api/branches'
import type { ProjectBranching } from '@/api/branches'

export const STATE: Record<Branch['state'], { label: string; tone: string }> = {
  none: { label: tr('branches.noBranch'), tone: 'border-border text-muted-foreground' },
  planned: { label: tr('branches.planned'), tone: 'border-border text-muted-foreground' },
  open: { label: tr('branches.inProgress'), tone: 'border-accent-line/30 bg-accent-line/10 text-accent-line' },
  checking: { label: tr('branches.checking'), tone: 'border-accent-line/30 bg-accent-line/10 text-accent-line' },
  review: { label: tr('branches.readyForYou'), tone: 'border-warning/35 bg-warning/10 text-warning' },
  merging: { label: tr('branches.merging'), tone: 'border-accent-line/30 bg-accent-line/10 text-accent-line' },
  merged: { label: tr('branches.merged'), tone: 'border-success/35 bg-success/10 text-success' },
  closed: { label: tr('branches.setAside'), tone: 'border-border text-muted-foreground' },
}

/** The pill: an open pull request still being checked, failing or clashing is not ready for anyone. */
export function standing(branch: Branch): { label: string; tone: string } {
  const pull = branch.pull_request
  if (branch.state !== 'review') return STATE[branch.state]
  if (pull?.conflicts) return { label: tr('branches.conflicts'), tone: 'border-destructive/35 bg-destructive/10 text-destructive-foreground' }
  if (pull?.checks_state === 'failed') return { label: tr('branches.checksFailed'), tone: 'border-destructive/35 bg-destructive/10 text-destructive-foreground' }
  if (pull?.checks_state === 'running' || pull?.checks_state === 'waiting') return { label: tr('branches.checking'), tone: STATE.checking.tone }
  return branch.can.merge.allowed ? { label: tr('branches.readyToMerge'), tone: STATE.merged.tone } : STATE.review
}

/** What the person is told before a merge, as the things they will notice. */
export function mergeWords(branch: Branch, settings: ProjectBranching): string {
  const { branch: name, base } = branch
  return [
    settings.merge === 'squash' ? tr('branches.mergeAsOneCommit', { branch: name, base }) : tr('branches.mergeGoesInto', { branch: name, base }),
    branch.pull_request === null && tr('branches.mergeChecksFirst', { base }),
    branch.separate_folder ? tr('branches.mergeRemovesFolder') : tr('branches.mergeRemovesBranch'),
    branch.pull_request !== null && tr('branches.mergeKeepsRemote'),
  ].filter(Boolean).join(' ')
}
