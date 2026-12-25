// One job: the way from an AYLUL agent's reply to a project's Planner, and the way back.

import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Forward } from 'lucide-react'
import { useContext, useState } from 'react'
import { cn } from 'cn'
import { agentsQuery } from '@/api/aylul-profiles'
import type { ThreadEntry } from '@/api/threads'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { passOnMessages } from './pass-on-messages'
import { PassOnForm } from './pass-on-form'
import { PassingAgent } from './use-pass-on'

/** Always in sight under the newest reply; under the others with their other actions. */
export function PassOn({ reply, newest }: { reply: ThreadEntry; newest: boolean }) {
  const t = useMessages(passOnMessages)
  const agent = useContext(PassingAgent)
  // Closed half way it stays as it was, and so does a send that is still on its way.
  const [opened, setOpened] = useState<'no' | 'now' | 'before'>('no')
  if (agent === null || reply.kind !== 'AgentMessage' || reply.body.trim() === '') return null
  return <>
    <Button type="button" variant="ghost" size="xs" onClick={() => setOpened('now')}
      className={cn('text-muted-foreground', !newest && 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100')}>
      <Forward aria-hidden className="rtl:-scale-x-100" />{t('pass')}
    </Button>
    {opened !== 'no' && <PassOnForm agent={agent} reply={reply} open={opened === 'now'}
      onClose={arrived => setOpened(arrived ? 'no' : 'before')} />}
  </>
}

/** Where a message of the person's was begun: a link for them alone. The Planner is told nothing of it. */
export function PassedFrom({ card }: { card: ThreadEntry['card'] | undefined }) {
  if (card?.kind !== 'passed_on' || typeof card.project_id !== 'string' || typeof card.thread_id !== 'string') return null
  return <WayBack agent={card.agent} projectId={card.project_id} threadId={card.thread_id} ordinal={card.ordinal} />
}

function WayBack({ agent, projectId, threadId, ordinal }: { agent: unknown; projectId: string; threadId: string; ordinal: unknown }) {
  const t = useMessages(passOnMessages)
  const agents = useQuery(agentsQuery)
  return (
    <Link to="/projects/$projectId/threads/$threadId" params={{ projectId, threadId }} hash={`entry-${ordinal}`}
      className="text-xs text-muted-foreground underline underline-offset-2 hover:text-foreground">
      {t('from')} <bdi>{agents.data?.agents.find(one => one.slug === agent)?.name ?? 'AYLUL'}</bdi>
    </Link>
  )
}
