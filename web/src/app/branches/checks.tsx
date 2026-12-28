// One job: a pull request and its checks as GitHub answered last, the failed ones named.
import { tr } from '@/i18n'
import { cn } from 'cn'
import { CircleCheck, CircleDashed, CircleX, ExternalLink, GitPullRequest, LoaderCircle, MinusCircle } from 'lucide-react'
import type { PullCheck, PullRequestRead } from '@/api/branches'

const MARK = {
  failed: { icon: CircleX, tone: 'text-destructive-foreground', word: 'failed' },
  running: { icon: LoaderCircle, tone: 'animate-spin text-accent-line motion-reduce:animate-none', word: 'running' },
  passed: { icon: CircleCheck, tone: 'text-success', word: 'passed' },
  skipped: { icon: MinusCircle, tone: 'text-faint-foreground', word: 'skipped' },
} as const

export function PullRequest({ pull }: { pull: PullRequestRead }) {
  return (
    <div className="space-y-1.5">
      <a href={pull.url} target="_blank" rel="noreferrer"
        className="group flex w-fit max-w-full min-w-0 items-start gap-2 rounded-md text-[13px] outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
        <GitPullRequest aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
        <span className="min-w-0">
          <bdi className="font-medium group-hover:underline">{pull.title}</bdi>{' '}
          <span className="text-muted-foreground">#{pull.number}{pull.state === 'closed' ? ` · ${tr('branches.pullClosed')}` : ''}</span>
        </span>
        <ExternalLink aria-label={tr('branches.openOnGithub')} className="mt-0.5 size-3.5 shrink-0 text-muted-foreground group-hover:text-foreground" />
      </a>
      <Checks pull={pull} />
    </div>
  )
}

function Checks({ pull }: { pull: PullRequestRead }) {
  if (pull.state !== 'open') return null
  if (pull.checks_state === 'waiting') return <p className="flex items-center gap-2 text-xs text-muted-foreground">
    <CircleDashed aria-hidden className="size-3.5" />{tr('branches.waitingForGithubToStartTheChecks')}
  </p>
  const loud = pull.checks.filter(check => check.state === 'failed' || check.state === 'running')
    .sort((a, b) => Number(b.state === 'failed') - Number(a.state === 'failed'))
  const quiet = pull.checks.filter(check => check.state === 'passed' || check.state === 'skipped')
  if (pull.checks.length === 0) return null
  const passed = quiet.filter(check => check.state === 'passed').length
  return (
    <div className="space-y-1 text-xs">
      {loud.length > 0 && <ul aria-label={tr('branches.checks')} className="space-y-1">{loud.map((check, at) => <Check key={at} check={check} />)}</ul>}
      {quiet.length > 0 && <details className="group">
        <summary className="flex w-fit cursor-pointer list-none items-center gap-2 rounded text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
          <CircleCheck aria-hidden className="size-3.5 text-success" />
          {tr('branches.ofChecksPassed', { count: pull.checks.length, passed })}
        </summary>
        <ul className="mt-1 space-y-1 ps-5">{quiet.map((check, at) => <Check key={at} check={check} />)}</ul>
      </details>}
    </div>
  )
}

function Check({ check }: { check: PullCheck }) {
  const { icon: Icon, tone, word } = MARK[check.state]
  return (
    <li className="flex min-w-0 items-center gap-2">
      <Icon aria-hidden className={cn('size-3.5 shrink-0', tone)} />
      <bdi className="min-w-0 truncate font-medium">{check.name}</bdi>
      <span className={cn('shrink-0', check.state === 'failed' ? 'text-destructive-foreground' : 'text-muted-foreground')}>{word}</span>
      {check.url !== null && <a href={check.url} target="_blank" rel="noreferrer" aria-label={tr('branches.openOnGithub2', { check: check.name })}
        className="shrink-0 rounded text-muted-foreground hover:text-foreground"><ExternalLink aria-hidden className="size-3" /></a>}
    </li>
  )
}
