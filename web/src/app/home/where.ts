// One job: where a project is, what comes next there and who does it, from what was read and nothing else.
import type { components } from '@/api/schema'
import type { ProjectRecent, RecentPart } from '@/api/recent'
import { linkOptions } from '@tanstack/react-router'
import { useMessages } from '@/i18n'
import { useAgo } from './ago'
import type { Day } from './feed'
import { placeOf } from './place'
import { useStandingWords } from './standing-words'
import { whereMessages } from './where-messages'

type Stage = components['schemas']['Stage']

const missing = (row: ProjectRecent, ...parts: RecentPart[]) => row.unread.some(({ part }) => parts.includes(part))

/** Whether the project has a plan at all; undefined until that is read. */
export const hasPlan = (row: ProjectRecent | undefined): boolean | undefined =>
  row?.plans == null ? undefined : row.plans.approved + row.plans.draft > 0

export interface Next {
  /** `null` is the person; else the agent as Core names it. */
  readonly agent: string | null
  readonly what: string
  /** `what` is a title somebody wrote, and takes its own direction. */
  readonly title: boolean
  readonly to: ReturnType<typeof placeOf> | ReturnType<typeof newSession> | ReturnType<typeof tasksOf> | ReturnType<typeof designOf>
}

const newSession = (projectId: string) => linkOptions({ to: '/projects/$projectId/new', params: { projectId } })
const tasksOf = (projectId: string) => linkOptions({ to: '/projects/$projectId/tasks', params: { projectId } })
const designOf = (projectId: string, view: 'vision' | 'map' | 'roadmap') =>
  linkOptions({ to: '/projects/$projectId/workspace', params: { projectId }, search: { view } })

/** The words for one project. Each answers null where what it would say was not read. */
export function useWhere() {
  const t = useMessages(whereMessages)
  const words = useStandingWords()
  const ago = useAgo()

  /** How far its plans are, in counts and never in a percentage. */
  const place = (row: ProjectRecent, day: Day | undefined): string => {
    if (row.plans === null || row.tasks === null) return t('unread')
    const { plans, tasks } = row
    if (plans.approved === 0) return plans.draft === 0 ? t('noPlan') : t('draft')
    const running = day?.working.filter(({ item }) => item.at.task !== null).length ?? 0
    return [
      tasks.total === 0 ? t('noTasks') : tasks.done === tasks.total ? t('allDone', { total: tasks.total }) : t('tasksDone', { done: tasks.done, total: tasks.total }),
      ...running > 0 ? [t('running', { n: running })] : [],
      ...plans.draft > 0 ? [t('drafts', { n: plans.draft })] : [],
    ].join(' · ')
  }

  /** The first thing that holds the project up, else what an agent is at, else what a person could begin. */
  const next = (projectId: string, row: ProjectRecent | undefined, day: Day | undefined, stage: Stage | undefined): Next | null => {
    if (day === undefined) return null
    const you = (what: Parameters<typeof t>[0], to: Next['to']): Next => ({ agent: null, what: t(what), title: false, to })
    const [waits] = day.waiting
    if (waits !== undefined) return you(ANSWER[waits.item.kind] ?? 'seeWaiting', placeOf(projectId, waits.item.kind, waits.item.at))
    const [stop] = day.stopped
    if (stop !== undefined) return you(stop.item.cause === 'sign_in' ? 'signIn' : 'seeStopped', placeOf(projectId, 'stopped', stop.item.at))
    const [works] = day.working
    if (works !== undefined) return { agent: works.item.agent, what: works.item.title, title: true, to: placeOf(projectId, 'working', works.item.at) }
    // Something that could not be read may be what comes first.
    if (day.unread.length > 0 || row?.plans == null || row.tasks === null) return null
    const [open] = day.unsettled
    if (open !== undefined) {
      return { agent: 'Planner', what: t(open.item.kind === 'to_judge' ? 'judge' : 'goBack'), title: false, to: placeOf(projectId, open.item.kind, open.item.at) }
    }
    if (row.plans.approved > 0) return row.tasks.done < row.tasks.total ? you('startTask', tasksOf(projectId)) : you('whatNext', newSession(projectId))
    if (row.plans.draft > 0) return you('finishDraft', newSession(projectId))
    switch (stage) {
      case undefined: return null
      case 'idea': return you('begin', newSession(projectId))
      case 'vision': return you('finishVision', designOf(projectId, 'vision'))
      case 'map': return you('finishMap', designOf(projectId, 'map'))
      case 'roadmap': return you('finishRoadmap', designOf(projectId, 'roadmap'))
      case 'plans': return you('firstPlan', newSession(projectId))
    }
  }

  return {
    place, next,
    who: (step: Next): string => t('next', { who: step.agent === null ? t('you') : words.agent(step.agent) }),
    /** A turn that runs is no last time: it says that somebody is at work. */
    last: (row: ProjectRecent, lost: readonly RecentPart[], day: Day | undefined): string =>
      day !== undefined && day.working.length > 0 ? t('workNow')
        : row.last_at !== null ? t('lastWork', { ago: ago(row.last_at * 1000) })
        : lost.includes('activity') || lost.includes('turns') || missing(row, 'activity', 'turns') ? t('lastUnread') : t('noWork'),
  }
}

const ANSWER: Readonly<Record<string, 'answerPermission' | 'answerQuestion' | 'decideProposal' | 'approvePlan' | 'decideTask' | 'lookOver'>> = {
  permission: 'answerPermission', question: 'answerQuestion', vision: 'decideProposal', map: 'decideProposal', roadmap: 'decideProposal',
  decision: 'decideProposal', plan: 'approvePlan', conflict: 'decideTask', handed_back: 'decideTask', result: 'lookOver',
}
