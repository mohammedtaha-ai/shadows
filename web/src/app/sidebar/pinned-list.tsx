// One job: the Pinned group over the projects or agents, shown while it holds a
// conversation that still exists.

import { useQueries } from '@tanstack/react-query'
import { useState } from 'react'
import { agentThreadsQuery } from '@/api/aylul-profiles'
import { threadsQuery } from '@/api/threads'
import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { usePinnedThreads } from './pinned-threads'
import { SectionHeading } from './section-heading'
import { ThreadList } from './thread-list'
import type { Workspace } from './workspace'

export function PinnedList({ workspace, selected }: { workspace: Workspace; selected?: string }) {
  const t = useMessages(sidebarMessages)
  const [open, setOpen] = useState(true)
  const { pins } = usePinnedThreads()
  // Each project's or agent's list is read once, whatever it has pinned.
  const lists = [...new Map(pins
    .filter(pin => (pin.profile !== undefined) === (workspace === 'aylul'))
    .map(pin => [pin.profile ?? pin.project, pin])).values()]
  const answers = useQueries({
    queries: lists.map(pin => pin.profile === undefined ? threadsQuery(pin.project) : agentThreadsQuery(pin.profile)),
  })
  const live = lists.filter((_, index) =>
    answers[index]?.data?.some(thread => pins.some(pin => pin.thread === thread.id)))
  if (live.length === 0) return null
  return (
    <section>
      <SectionHeading label={t('pinned')} open={open} controls="pinned-section" onToggle={() => setOpen(!open)} />
      <div id="pinned-section" className="space-y-0.5">
        {open && live.map(pin => (
          <ThreadList key={pin.profile ?? pin.project} projectId={pin.project} profile={pin.profile} selected={selected} show="pinned" />
        ))}
      </div>
    </section>
  )
}
