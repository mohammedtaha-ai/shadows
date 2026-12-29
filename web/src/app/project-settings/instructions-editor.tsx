import { tr } from '@/i18n'
import { SkeletonContent } from '@/components/ui/skeleton'
// Each save is a new version on the daemon; nothing earlier is overwritten. A
// running Planner hears of the change before its next turn, never mid-turn.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState, type ReactNode } from 'react'
import { type InstructionsVersion, saveInstructions, saveDesignerInstructions, saveDesignerInstructionsAnswer } from '@/api/projects'
import { attemptFor } from '@/api/command-id'
import { instructionsQuery } from '@/api/projects'
import { saveInstructionsAnswer } from '@/api/projects'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { useInstructionDraft } from './settings-drafts'
import { when } from './when'

/** The role's instructions, folded away until asked for; `onOpen` reports the person's choice. */
export function InstructionsPanel({ open, onOpen, children }: {
  open: boolean
  onOpen: (open: boolean) => void
  children: ReactNode
}) {
  return (
    <details open={open} onToggle={event => { if (event.currentTarget.open !== open) onOpen(event.currentTarget.open) }} className="space-y-3">
      <summary className="cursor-pointer text-sm font-medium">{tr('projectSettings.instructions')}</summary>
      {children}
    </details>
  )
}

export function InstructionsEditor({ projectId, open, onOpen }: {
  projectId: string
  open: boolean
  onOpen: (open: boolean) => void
}) {
  const saved = useQuery(instructionsQuery(projectId))

  return (
    <InstructionsPanel open={open} onOpen={onOpen}>
      <div className="space-y-1">
        <h2 className="text-sm font-medium">{tr('projectSettings.plannerInstructions')}</h2>
        <p className="text-xs text-muted-foreground">
          {tr('projectSettings.givenToThePlannerInThisProject')}
        </p>
      </div>
      {saved.isPending && <SkeletonContent label={tr('projectSettings.loadingInstructions')} layout="form" />}
      {saved.error !== null && <ErrorLine error={saved.error} />}
      {saved.data !== undefined && <InstructionFields projectId={projectId} saved={saved.data} />}
    </InstructionsPanel>
  )
}

export function InstructionFields({ projectId, saved, designer = false }: {
  projectId: string
  saved: InstructionsVersion | null
  designer?: boolean
}) {
  const queryClient = useQueryClient()
  const stored = useInstructionDraft(projectId, designer ? 'designer-codex' : 'planner')
  const [draft, setDraftState] = useState(stored.text ?? saved?.body ?? '')
  const setDraft = (text: string) => {
    setDraftState(text)
    if (text === (saved?.body ?? '')) stored.discard()
    else stored.setText(text)
  }
  // The version the draft was last in step with. A newer one — this page's
  // own save, or another tab's brought by a refetch — replaces the text only
  // when the person has not changed it since; unsaved edits, including those
  // typed while a save was on its way, are never overwritten.
  const [base, setBase] = useState(saved)
  if ((saved?.number ?? 0) !== (base?.number ?? 0)) {
    setBase(saved)
    if (draft === (base?.body ?? '')) setDraft(saved?.body ?? '')
  }
  // A draft equal to the saved text is no edit, so a later version replaces it.
  if (stored.text !== undefined && draft === (saved?.body ?? '')) stored.discard()

  const save = useMutation({
    mutationFn: ({ commandId, body }: { commandId: string; body: string }) =>
      (designer ? saveDesignerInstructions : saveInstructions)(projectId, commandId, body),
    onSuccess: async (version) => {
      stored.setAttempt(null)
      await (designer ? saveDesignerInstructionsAnswer : saveInstructionsAnswer)(queryClient, projectId, version)
    },
  })

  const submit = () => {
    // A retry of the same text reuses its command id; changed text is new.
    const attempt = attemptFor(stored.attempt(), { body: draft })
    stored.setAttempt(attempt)
    save.mutate({ commandId: attempt.commandId, body: draft })
  }

  const unchanged = draft === (saved?.body ?? '')

  return (
    <div className="space-y-2">
      <textarea
        dir="auto"
        aria-label={designer ? tr('projectSettings.codexDesignerInstructions') : tr('projectSettings.plannerInstructions')}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        rows={10}
        placeholder={designer ? tr('projectSettings.projectSpecificDesignInstructions') : tr('projectSettings.howThePlannerShouldWorkInThis')}
        className="w-full resize-y rounded-lg border border-input bg-input-background px-3 py-2 text-sm text-foreground outline-none placeholder:text-faint-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"
      />
      <div className="flex items-center gap-3">
        <Button size="sm" onClick={submit} disabled={save.isPending || unchanged}>
          {designer ? tr('projectSettings.saveDesignerInstructions') : tr('projectSettings.save')}
        </Button>
        {!unchanged && (
          <Button size="sm" variant="outline" onClick={() => { stored.discard(); setDraftState(saved?.body ?? '') }}>
            {tr('projectSettings.discardChanges')}
          </Button>
        )}
        <span className="text-xs text-faint-foreground">
          {saved === null
            ? tr('projectSettings.notSavedYet')
            : tr('projectSettings.lastChangedVersion', { created_at: when(saved.created_at), number: saved.number })}
        </span>
      </div>
      {save.error !== null && <ErrorLine error={save.error} />}
    </div>
  )
}
