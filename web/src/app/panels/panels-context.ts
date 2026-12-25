import { createContext, useContext, type RefObject } from 'react'
import type { Plan, PlanTask } from '@/api/workflows'
import type { FileView } from '@/app/editor'
import type { FilePlace } from '../open-file'
import type { PanelContext, PanelEntry } from './panel'
import type { PanelLayout } from './layouts'

/** What the open conversation does for a panel; nothing on a project's other pages. */
export interface ConversationActions {
  /** Points the next message at a task of the plan shown. */
  pointAt(plan: Plan, task: PlanTask): void
}

export interface Panels {
  /** Undefined where no project is open: then there is no side panel. */
  readonly context: PanelContext | undefined
  /** The panels the "+" menu lists here. */
  readonly offered: readonly PanelEntry[]
  readonly layout: PanelLayout
  /** Too narrow for two panes: an open panel takes the page's place. */
  readonly narrow: boolean
  /** Shows a panel, with what it should show when `state` is given. */
  open(id: string, state?: unknown): void
  /** Shows a file of the project in the files panel, at its line. */
  openFile(place: FilePlace, view?: FileView): void
  /** Closes it, and goes back to where it was opened from. */
  closeFile(): void
  /** The `at` of the file the person just opened, which takes the keyboard; null once it is not news. */
  readonly arrived: number | null
  closeTab(id: string): void
  setState(id: string, state: unknown): void
  toggle(): void
  close(): void
  readonly toggleRef: RefObject<HTMLButtonElement | null>
  readonly conversation: RefObject<ConversationActions | null>
  /** The open conversation offers its actions, and takes them back when it closes. */
  offerConversation(actions: ConversationActions): () => void
  /** Where the conversation draws the panels only it can fill, by panel id. */
  readonly slots: Readonly<Record<string, HTMLElement | null>>
  setSlot(id: string, slot: HTMLElement | null): void
}

export const PanelsContext = createContext<Panels | null>(null)

export function usePanels(): Panels {
  const value = useContext(PanelsContext)
  if (value === null) throw new Error('panels are used outside the shell')
  return value
}
