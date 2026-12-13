// Unsaved instruction text and the last save attempt live for as long as the
// settings page is open, per project and instruction owner, so switching the
// role, the CLI or the project never loses or mixes them.

import { createContext, useContext, useState } from 'react'
import type { Attempt } from '@/api/command-id'

export type InstructionOwner = 'planner' | 'designer-codex'

type Entry = { draft?: string; attempt: Attempt | null }
export type Drafts = Map<string, Entry>

/** The page provides one store; a form outside the page keeps its own. */
export const DraftsContext = createContext<Drafts | null>(null)

export type InstructionDraft = {
  /** The typed text, or undefined while the person has not edited this owner's text. */
  text: string | undefined
  setText: (text: string) => void
  /** Drops the edit, so the field follows the saved version again. */
  discard: () => void
  attempt: () => Attempt | null
  setAttempt: (attempt: Attempt | null) => void
}

export function useInstructionDraft(projectId: string, owner: InstructionOwner): InstructionDraft {
  const [own] = useState<Drafts>(() => new Map())
  const drafts = useContext(DraftsContext) ?? own
  const key = `${projectId}:${owner}`
  const entry = () => drafts.get(key) ?? { attempt: null }
  return {
    text: drafts.get(key)?.draft,
    setText: text => drafts.set(key, { ...entry(), draft: text }),
    discard: () => drafts.set(key, { ...entry(), draft: undefined }),
    attempt: () => entry().attempt,
    setAttempt: attempt => drafts.set(key, { ...entry(), attempt }),
  }
}
