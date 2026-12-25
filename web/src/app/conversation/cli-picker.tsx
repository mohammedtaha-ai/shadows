
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ChevronDown, Laptop, Lock } from 'lucide-react'
import { useRef } from 'react'
import { setThreadHarness } from '@/api/threads'
import { type Attempt, attemptFor } from '@/api/command-id'
import { harnessesQuery } from '@/api/harnesses'
import { reopenSession } from '@/api/sessions'
import { saveThreadHarnessAnswer } from '@/api/threads'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useMessages } from '@/i18n'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'

/** The harness kind of AYLUL's brain, offered in the assistant project only. */
export const AYLUL_HARNESS = 'aylul'

export function CliPicker({
  projectId,
  threadId,
  harness,
  label,
  locked,
  assistant = false,
}: {
  assistant?: boolean
  projectId: string
  threadId: string
  /** The thread's harness kind, and how it reads. */
  harness: string
  label: string
  /** The thread has run a turn, or is a fork: its harness is fixed
   * (`HARNESS_LOCKED`). */
  locked: boolean
}) {
  const t = useMessages(conversationMessages)
  const queryClient = useQueryClient()
  const pending = useRef<Attempt | null>(null)

  const change = useMutation({
    mutationFn: ({ commandId, kind }: { commandId: string; kind: string }) =>
      setThreadHarness(threadId, commandId, kind),
    onSuccess: async (thread) => {
      pending.current = null
      await saveThreadHarnessAnswer(queryClient, projectId, thread)
      reopenSession(queryClient, threadId)
    },
  })

  if (locked) {
    return (
      <Tooltip>
        <TooltipTrigger
          render={
            <span
              aria-label={t('cliLocked')}
              className="flex items-center gap-1 px-1.5 text-xs text-muted-foreground"
            />
          }
        >
          <Lock aria-hidden className="size-3" />
          {label}
        </TooltipTrigger>
        <TooltipContent>
          {t('cliFixed')}
        </TooltipContent>
      </Tooltip>
    )
  }

  const pick = (kind: string) => {
    if (kind === harness || change.isPending) return
    pending.current = attemptFor(pending.current, { harness: kind })
    change.mutate({ commandId: pending.current.commandId, kind })
  }

  return (
    <span className="flex items-center gap-2">
      <CliMenu
        harness={harness}
        label={label}
        onPick={pick}
        disabled={change.isPending}
        assistant={assistant}
      />
      {change.error !== null && <ErrorLine error={change.error} />}
    </span>
  )
}

/** The menu of CLIs, picking `harness`. A draft (no thread yet) holds the
 * pick itself; an open thread changes its harness through `CliPicker`. */
export function CliMenu({
  harness,
  label,
  onPick,
  disabled = false,
  assistant = false,
}: {
  harness: string
  label: string
  /** AYLUL's project offers only `aylul`; every other project never does. */
  assistant?: boolean
  onPick: (kind: string) => void
  disabled?: boolean
}) {
  const t = useMessages(conversationMessages)
  const core = useCoreWords()
  const harnesses = useQuery(harnessesQuery).data
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant="ghost" size="sm" title={t('cli')} disabled={disabled} className="text-sm font-normal" />}>
        <Laptop aria-hidden />
        {label}
        <ChevronDown aria-hidden className="text-muted-foreground" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <DropdownMenuRadioGroup value={harness} onValueChange={(v: string) => onPick(v)}>
          {(harnesses ?? []).filter((h) => (h.kind === AYLUL_HARNESS) === assistant).map((h) => (
            <DropdownMenuRadioItem key={h.kind} value={h.kind} disabled={!h.available}>
              <span>{h.label}</span>
              {!h.available && <span className="text-xs text-muted-foreground">{h.reason == null ? t('notAvailable') : core.why(h.reason)}</span>}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
