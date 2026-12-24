// One job: an open project's plans and pages beside its conversations.

import { cn } from 'cn'
import { Link } from '@tanstack/react-router'
import { ChevronRight, Clock, Layers, Settings } from 'lucide-react'
import { useState } from 'react'
import { useMessages } from '@/i18n'
import { sidebarMessages } from './messages'
import { listRow } from './row-style'
import { WorkflowList } from './workflow-list'

export function ProjectTools({ projectId, waiting, workflow, startOpen }: {
  projectId: string
  waiting: number
  workflow?: string
  /** The URL's project starts with its tools open; the others stay a list of conversations. */
  startOpen: boolean
}) {
  const t = useMessages(sidebarMessages)
  const [open, setOpen] = useState(startOpen)
  const sectionId = `project-${projectId}-tools`
  return (
    <div className="mt-0.5">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={sectionId}
        onClick={() => setOpen(!open)}
        className={cn(listRow(false), 'text-muted-foreground')}
      >
        <span>{t('projectTools')}</span>
        <ChevronRight aria-hidden className={cn('size-3.5 transition-transform duration-150 motion-reduce:transition-none', open ? 'rotate-90' : 'rtl:-scale-x-100')} />
      </button>
      <div id={sectionId} className="space-y-0.5 ps-2">
        {open && (
          <>
            {waiting === 0 && <WaitingLink projectId={projectId} waiting={0} />}
            <WorkflowList projectId={projectId} selected={workflow} />
            <Link to="/projects/$projectId/workspace" params={{ projectId }} className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
              <Layers aria-hidden className="size-4 text-muted-foreground" />
              {t('workspace')}
            </Link>
            <Link to="/projects/$projectId/settings" params={{ projectId }} className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
              <Settings aria-hidden className="size-4 text-muted-foreground" />
              {t('projectSettings')}
            </Link>
          </>
        )}
      </div>
    </div>
  )
}

/** What waits for an answer in one project; its count shows while there is any. */
export function WaitingLink({ projectId, waiting }: { projectId: string; waiting: number }) {
  const t = useMessages(sidebarMessages)
  return (
    <Link to="/projects/$projectId/waiting" params={{ projectId }} className={listRow(false)} activeProps={{ 'aria-current': 'page', className: listRow(true) }}>
      <Clock aria-hidden className="size-4 text-muted-foreground" />
      {t('waitingForYou')}
      {waiting > 0 && <span className="ms-auto rounded-full bg-warning/15 px-1.5 text-xs text-warning">{waiting}</span>}
    </Link>
  )
}
