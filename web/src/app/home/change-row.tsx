// One job: one thing that happened as a row that opens where it is read.
import { ClipboardCheck, Gavel, MessageCircleQuestionMark, PencilLine } from 'lucide-react'
import type { RecentChange } from '@/api/recent'
import { useMessages } from '@/i18n'
import { type Look, TASK_STATE_LOOK, taskState, TONE_CLASS, useTaskStateWord } from '../task-state'
import { useAgo } from './ago'
import { changesMessages } from './changes-messages'
import { Row, Said } from './rows'

const KIND = {
  task_stopped: { look: TASK_STATE_LOOK.stopped, word: 'taskStopped' },
  plan_approved: { look: { icon: ClipboardCheck, tone: 'good' }, word: 'planApproved' },
  decision_accepted: { look: { icon: Gavel, tone: 'good' }, word: 'decisionAccepted' },
  question_asked: { look: { icon: MessageCircleQuestionMark, tone: 'attention' }, word: 'questionAsked' },
} as const satisfies Record<Exclude<RecentChange['kind'], 'task_done'>, { look: Look; word: keyof typeof changesMessages.en }>

/** What a newer Core tells and this page has no word for. */
const OTHER = { look: { icon: PencilLine, tone: 'quiet' }, word: 'other' } as const

export function ChangeRow({ projectId, change }: { projectId: string; change: RecentChange }) {
  const t = useMessages(changesMessages)
  const ago = useAgo()
  const state = useTaskStateWord()
  const told = (): { look: Look; word: string } => {
    if (change.kind === 'task_done') {
      // A mark that nothing stands behind does not read as plainly done.
      const done = taskState({ done: true, attempt: null, standsOver: change.stands_over })
      return { look: TASK_STATE_LOOK[done], word: t('taskIs', { state: state(done) }) }
    }
    const { look, word } = Object.hasOwn(KIND, change.kind) ? KIND[change.kind] : OTHER
    return { look, word: t(word) }
  }
  const { look, word } = told()
  return <Row projectId={projectId} kind={change.kind} at={change.at} look={look} title={change.title}
    said={<Said><span className={TONE_CLASS[look.tone].text}>{word}</span><bdi>{ago(change.when * 1000)}</bdi></Said>} />
}
