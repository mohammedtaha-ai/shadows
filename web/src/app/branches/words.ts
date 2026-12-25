// One job: what each state of a plan's branch is called, and what merging it will do.
import type { Branch } from '@/api/branches'
import type { ProjectBranching } from '@/api/branches'

export const STATE: Record<Branch['state'], { label: string; tone: string }> = {
  none: { label: 'No branch', tone: 'border-border text-muted-foreground' },
  planned: { label: 'Planned', tone: 'border-border text-muted-foreground' },
  open: { label: 'In progress', tone: 'border-accent-line/30 bg-accent-line/10 text-accent-line' },
  checking: { label: 'Checking', tone: 'border-accent-line/30 bg-accent-line/10 text-accent-line' },
  review: { label: 'Ready for you', tone: 'border-warning/35 bg-warning/10 text-warning' },
  merging: { label: 'Merging', tone: 'border-accent-line/30 bg-accent-line/10 text-accent-line' },
  merged: { label: 'Merged', tone: 'border-success/35 bg-success/10 text-success' },
  closed: { label: 'Set aside', tone: 'border-border text-muted-foreground' },
}

/** The pill: an open pull request still being checked, failing or clashing is not ready for anyone. */
export function standing(branch: Branch): { label: string; tone: string } {
  const pull = branch.pull_request
  if (branch.state !== 'review') return STATE[branch.state]
  if (pull?.conflicts) return { label: 'Conflicts', tone: 'border-destructive/35 bg-destructive/10 text-destructive-foreground' }
  if (pull?.checks_state === 'failed') return { label: 'Checks failed', tone: 'border-destructive/35 bg-destructive/10 text-destructive-foreground' }
  if (pull?.checks_state === 'running' || pull?.checks_state === 'waiting') return { label: 'Checking', tone: STATE.checking.tone }
  return branch.can.merge.allowed ? { label: 'Ready to merge', tone: STATE.merged.tone } : STATE.review
}

/** What the person is told before a merge, as the things they will notice. */
export function mergeWords(branch: Branch, settings: ProjectBranching): string {
  const how = settings.merge === 'squash' ? ' as one commit' : ''
  const first = branch.pull_request === null ? ` The newest ${branch.base} is brought in and the checks run once more first.` : ''
  const folder = branch.separate_folder ? ', with its separate folder' : ''
  const remote = branch.pull_request === null ? '' : ' The copy on GitHub stays.'
  return `The work on ${branch.branch} goes into ${branch.base}${how}.${first} Then the branch is removed from this computer${folder}.${remote}`
}
