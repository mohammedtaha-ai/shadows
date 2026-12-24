// One job: who runs on what — the model each role starts on, in general or in one project.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { type Role, type RoleModel, roleModelsQuery, saveRoleModelsAnswer, setRoleModel } from '@/api/role-models'
import { invalidateExecutorChoices } from '@/api/runs'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from './error-line'
import { RunsOnFields } from './executor-choice'
import { NOTHING_CHOSEN, runsOnText, useRunsOn } from './runs-on'

const ROLES: { id: Role; label: string; unset: string }[] = [
  { id: 'planner', label: 'Planner', unset: 'The model you used last' },
  { id: 'designer', label: 'Designer', unset: 'The model you used last' },
  { id: 'executor', label: 'Executors', unset: 'Chosen for each task, by you or the Planner' },
]

/** `projectId` null edits the general choices, which a project without its own follows. */
export function RoleModels({ projectId }: { projectId: string | null }) {
  const answer = useQuery(roleModelsQuery(projectId))
  const [open, setOpen] = useState<Role | null>(null)
  if (answer.error !== null) return <ErrorLine error={answer.error} onRetry={() => void answer.refetch()} />
  if (answer.data === undefined) return <SkeletonContent label="Loading who runs on what…" />
  const { general, project } = answer.data
  return (
    <ul aria-label="Who runs on what" className="space-y-2">
      {ROLES.map(role => (
        <RoleRow key={role.id} {...role} projectId={projectId} open={open === role.id}
          onOpen={next => setOpen(next ? role.id : null)}
          own={(projectId === null ? general : project)?.[role.id] ?? null}
          general={projectId === null ? null : general[role.id]} />
      ))}
    </ul>
  )
}

function RoleRow({ id, label, unset, projectId, own, general, open, onOpen }: {
  id: Role
  label: string
  unset: string
  projectId: string | null
  own: RoleModel | null
  general: RoleModel | null
  open: boolean
  onOpen: (open: boolean) => void
}) {
  const client = useQueryClient()
  const pending = useRef<Attempt | null>(null)
  const [edits, setEdits] = useState<RoleModel | null>(null)
  const effective = own ?? general
  const shown = useRunsOn(effective ?? NOTHING_CHOSEN)
  const selection = edits ?? effective ?? NOTHING_CHOSEN
  const state = useRunsOn(selection)
  const save = useMutation({
    mutationFn: (choice: RoleModel | null) => {
      pending.current = attemptFor(pending.current, { projectId, id, choice })
      return setRoleModel(id, pending.current.commandId, projectId, choice)
    },
    onSuccess: async saved => {
      pending.current = null
      await saveRoleModelsAnswer(client, projectId, saved)
      if (id === 'executor') void invalidateExecutorChoices(client)
      setEdits(null)
      onOpen(false)
    },
  })
  const same = own !== null && own.harness === selection.harness && own.model === selection.model && own.effort === selection.effort
  return (
    <li className="rounded-xl border border-border">
      <button type="button" aria-expanded={open} onClick={() => { setEdits(null); save.reset(); onOpen(!open) }}
        className="flex w-full items-center gap-3 rounded-xl px-4 py-3 text-start outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
        <span className="min-w-0 flex-1">
          <span className="block text-sm font-semibold">{label}</span>
          <span className="block break-words text-xs text-muted-foreground">
            {effective === null ? unset : runsOnText(effective, shown)}
          </span>
        </span>
        {projectId !== null && <span className="shrink-0 rounded-full bg-muted px-2 py-0.5 text-2xs font-semibold text-muted-foreground">
          {own !== null ? 'This project' : 'General'}
        </span>}
      </button>
      {open && (
        <form className="space-y-3 border-t border-border p-4" onSubmit={event => {
          event.preventDefault()
          if (!state.offered || save.isPending) return
          save.mutate({ ...selection, effort: state.efforts.length === 0 ? null : selection.effort })
        }}>
          <RunsOnFields label={label} value={selection} state={state} pending={save.isPending} onChange={setEdits} />
          <div className="flex gap-2">
            <Button type="submit" size="sm" disabled={!state.offered || same || save.isPending}>{save.isPending ? 'Saving…' : 'Save'}</Button>
            {own !== null && <Button type="button" size="sm" variant="outline" disabled={save.isPending} onClick={() => save.mutate(null)}>
              {projectId === null ? 'Clear' : 'Use the general choice'}
            </Button>}
          </div>
          {save.error && <ErrorLine error={save.error} />}
        </form>
      )}
    </li>
  )
}
