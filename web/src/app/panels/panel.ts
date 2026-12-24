// One job: what a side panel is. A new panel is one entry in `registry.ts`.
import type { LucideIcon } from 'lucide-react'
import type { ComponentType } from 'react'
import type { Project } from '@/api/projects'
import type { PlanningThread } from '@/api/threads'
import type { panelsMessages } from './messages'

/** What the open page is about. A panel decides from this alone whether it has something to show. */
export interface PanelContext {
  readonly projectId: string
  readonly project: Project
  /** The open conversation; undefined on a project's other pages. */
  readonly threadId?: string
  readonly thread?: PlanningThread
}

export interface PanelProps<State = unknown> {
  readonly context: PanelContext
  /** What this panel keeps for this session, as JSON; undefined until it saves something. It outlives a reload. */
  readonly state: State | undefined
  readonly onState: (next: State | undefined) => void
}

export interface PanelEntry {
  readonly id: string
  /** Its name, in the words of `messages.ts`. */
  readonly title: keyof typeof panelsMessages.en
  readonly icon: LucideIcon
  /** Whether the panel is offered here. A tab whose panel is not offered is not shown. */
  available(context: PanelContext): boolean
  readonly component: ComponentType<PanelProps>
  /** Opened by the conversation, not from the "+" menu, and gone after a reload. */
  readonly transient?: true
  /** Stays alive behind other tabs: a page or a shell that must not start again. */
  readonly keepMounted?: true
}

/** Declares a panel whose saved state is `State`. Only the panel itself writes its state, so the type holds. */
export function definePanel<State>(entry: Omit<PanelEntry, 'component'> & { component: ComponentType<PanelProps<State>> }): PanelEntry {
  return entry as unknown as PanelEntry
}
