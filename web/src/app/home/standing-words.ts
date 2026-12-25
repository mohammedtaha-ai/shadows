// One job: the word, the icon and the tone of each way something can stand, for every page that lists them.
//
// A newer Core may tell of a kind this page has no word for. It is still drawn, in the plainest words
// that are true of its list, so one row never takes the page with it.
import {
  ClipboardCheck, Flag, Gavel, Hourglass, KeyRound, type LucideIcon, MessageCircleQuestionMark, MessageSquareText, Moon, Network,
  ShieldQuestionMark, Target, TriangleAlert,
} from 'lucide-react'
import type { StandingPart, StandingStopped, StandingUnsettled, StandingWaiting } from '@/api/standing'
import { useMessages } from '@/i18n'
// The conversation tells why a turn stopped; what stopped here is told in its words.
import { turnStopMessages } from '../conversation/turn-stop-messages'
import { homeMessages } from '../home-messages'
import { type Look, TASK_STATE_LOOK, useTaskStateWord } from '../task-state'
import { useHeldWord } from '../works/held-word'
import { useClock } from './ago'
import { type Marked, type MarkState, markOf } from './feed'

const WAITING_ICON: Record<StandingWaiting['kind'], LucideIcon> = {
  permission: ShieldQuestionMark, question: MessageCircleQuestionMark, vision: Target, map: Network, roadmap: Flag, decision: Gavel,
  plan: ClipboardCheck, conflict: TriangleAlert, handed_back: TASK_STATE_LOOK.handed_back.icon, result: TASK_STATE_LOOK.waits_for_review.icon,
  message: MessageSquareText,
}

/** What the table holds of `key`, which may be one that a newer Core brought. */
const known = <K extends string, V>(table: Record<K, V>, key: K): V | undefined => Object.hasOwn(table, key) ? table[key] : undefined

export const waitingLook = (kind: StandingWaiting['kind']): Look =>
  ({ icon: known(WAITING_ICON, kind) ?? TASK_STATE_LOOK.handed_back.icon, tone: 'attention' })

const CAUSE_LOOK: Record<StandingStopped['cause'], Look> = {
  sign_in: { icon: KeyRound, tone: 'bad' },
  limit: { icon: Hourglass, tone: 'attention' },
  restart: TASK_STATE_LOOK.interrupted,
  no_commit: TASK_STATE_LOOK.failed,
  other: TASK_STATE_LOOK.failed,
}

export const stoppedLook = (cause: StandingStopped['cause']): Look => known(CAUSE_LOOK, cause) ?? CAUSE_LOOK.other

export const QUIET_LOOK: Look = { icon: Moon, tone: 'attention' }

const UNSETTLED_STATE = {
  to_judge: 'waits_for_review', checks_not_passed: 'check_failed', no_longer_holds: 'done_unpassed',
} as const satisfies Record<StandingUnsettled['kind'], keyof typeof TASK_STATE_LOOK>

export const unsettledLook = (kind: StandingUnsettled['kind']): Look => TASK_STATE_LOOK[known(UNSETTLED_STATE, kind) ?? 'waits_for_review']

export const MARK_LOOK: Record<MarkState, Look> = {
  needs: TASK_STATE_LOOK.handed_back, stopped: TASK_STATE_LOOK.stopped, unread: TASK_STATE_LOOK.unreadable, quiet: QUIET_LOOK,
  working: TASK_STATE_LOOK.working,
}

const PART = {
  permissions: 'partPermissions', questions: 'partQuestions', proposals: 'partProposals', plans: 'partPlans', turns: 'partTurns',
  runs: 'partRuns', works: 'partWorks', messages: 'partMessages',
} as const satisfies Record<StandingPart, keyof typeof homeMessages.en>

const PROPOSED = { vision: 'waitsVision', map: 'waitsMap', roadmap: 'waitsRoadmap', decision: 'waitsDecision', plan: 'waitsPlan' } as const

const AGENT: Readonly<Record<string, 'planner' | 'designer' | 'executor'>> = { Planner: 'planner', Designer: 'designer', Executor: 'executor' }

/** A word that opens a row of its own, inside another sentence. */
export const inSentence = (word: string) => word.charAt(0).toLowerCase() + word.slice(1)

export function useStandingWords() {
  const t = useMessages(homeMessages)
  const stop = useMessages(turnStopMessages)
  const state = useTaskStateWord()
  const keeps = useHeldWord()
  const clock = useClock()

  /** Why it stopped, short enough to stand in a line. */
  const cause = ({ cause: why, resets_at }: StandingStopped): string => {
    switch (why) {
      case 'sign_in': return stop('badgeSignIn')
      case 'restart': return stop('badgeRestart')
      case 'no_commit': return t('noCommit')
      case 'limit': return resets_at === null ? `${stop('badgeLimit')}${t('comma')}${stop('timeUnknown')}`
        : t(resets_at * 1000 > Date.now() ? 'limitUntil' : 'limitOver', { time: clock(resets_at * 1000) })
      case 'other':
      default: return state('failed')
    }
  }
  return {
    cause,
    /** An AYLUL agent goes by its own name; an external one has none here. */
    agent: (name: string | null): string => name === null ? t('outsideAgent') : AGENT[name] === undefined ? name : t(AGENT[name]),
    /** `held` is what keeps a finished work out; without it only the person's word is missing. */
    waits: ({ kind, held }: Pick<StandingWaiting, 'kind' | 'held'>): string => {
      switch (kind) {
        case 'permission': return t('asksPermission')
        case 'question': return t('asksYou')
        case 'message': return t('waitsMessage')
        case 'conflict': return t('waitsConflict')
        case 'handed_back': return state('handed_back')
        case 'result': {
          if (held == null) return t('waitsResult')
          const by = keeps(held.kind)
          return by === undefined ? t('waitsHeld') : `${t('waitsHeld')}: ${by}`
        }
        default: return t(known(PROPOSED, kind) ?? 'waitsOther')
      }
    },
    unsettled: (kind: StandingUnsettled['kind']): string => {
      const stands = known(UNSETTLED_STATE, kind)
      return stands === undefined ? t('unsettled') : state(stands)
    },
    quiet: (lastSign: number): string => t('quietSince', { time: clock(lastSign * 1000) }),
    part: (part: StandingPart): string => t(known(PART, part) ?? 'partOther'),
  }
}

/** What a mark says, for its title and a screen reader; null where nothing is going on. */
export function useMarkName() {
  const t = useMessages(homeMessages)
  const state = useTaskStateWord()
  const words = useStandingWords()
  return (day: Marked): string | null => {
    switch (markOf(day)) {
      case 'needs': return day.waiting.length === 1 ? t('needsYou') : t('waitingCount', { n: day.waiting.length })
      case 'stopped': return `${t('stopped')}: ${inSentence(words.cause(day.stopped[0]!.item))}`
      case 'unread': return state('unreadable')
      case 'quiet': return words.quiet(day.working.find(({ item }) => item.quiet)!.item.last_sign_at)
      case 'working': return state('working')
      case null: return null
    }
  }
}
