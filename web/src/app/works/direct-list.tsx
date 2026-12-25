// One job: the permissions to write in the person's folder that are in force, each with a way to withdraw it.

import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { type DirectGrant, invalidateWorkModes, withdrawDirect } from '@/api/work-modes'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { useMoment } from '../moment'
import { DecisionDialog } from './decision-dialog'
import { PathList } from './name-list'
import { Refusal } from './refusal'
import { settingsMessages } from './settings-messages'
import { useWorkCommand } from './use-work-command'
import { WorkName } from './work-name'

/** The longest a browser's timer can wait. */
const LONGEST = 2 ** 31 - 1

export function DirectList({ projectId, grants }: { projectId: string; grants: readonly DirectGrant[] }) {
  const t = useMessages(settingsMessages)
  const client = useQueryClient()
  const home = useRef<HTMLElement>(null)
  const [asking, setAsking] = useState<DirectGrant | null>(null)
  const [said, setSaid] = useState(false)
  const withdraw = useWorkCommand(
    ({ grant }: { grant: string }, commandId) => withdrawDirect(grant, commandId),
    async () => {
      setAsking(null)
      setSaid(true)
      await invalidateWorkModes(client, projectId)
    },
  )
  // Core tells nobody when a permission ends by the clock.
  const next = Math.min(...grants.flatMap(grant => grant.ends_at === null ? [] : [Date.parse(grant.ends_at)]))
  useEffect(() => {
    if (!Number.isFinite(next)) return
    const timer = setTimeout(() => void invalidateWorkModes(client, projectId), Math.min(Math.max(next - Date.now(), 0) + 1000, LONGEST))
    return () => clearTimeout(timer)
  }, [client, next, projectId])
  return (
    <section ref={home} tabIndex={-1} aria-label={t('directTitle')} className="space-y-3 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">
      <div className="space-y-1">
        <h2 className="text-sm font-semibold">{t('directTitle')}</h2>
        <p className="text-xs text-muted-foreground">{t('directNever')}</p>
      </div>
      {grants.length === 0 ? <p className="text-sm">{t('directNone')}</p>
        : <ul className="divide-y divide-border/70 rounded-xl border border-border bg-card">
          {grants.map(grant => <GrantRow key={grant.id} grant={grant} onWithdraw={() => { setSaid(false); withdraw.forget(); setAsking(grant) }} />)}
        </ul>}
      <p role="status" className="text-xs text-muted-foreground empty:hidden">{said && t('withdrawn')}</p>
      <DecisionDialog open={asking !== null} title={t('withdrawTitle')} about={t('withdrawAbout', { agent: asking?.agent ?? '' })} home={home} danger
        confirm={t('withdraw')} confirming={t('withdrawing')} pending={withdraw.pending}
        onConfirm={() => { if (asking !== null) withdraw.press({ grant: asking.id }) }} onClose={() => setAsking(null)}>
        <Refusal projectId={projectId} error={withdraw.error} />
      </DecisionDialog>
    </section>
  )
}

function GrantRow({ grant, onWithdraw }: { grant: DirectGrant; onWithdraw: () => void }) {
  const t = useMessages(settingsMessages)
  const moment = useMoment()
  return (
    <li className="flex flex-wrap items-start justify-between gap-3 px-3 py-2.5">
      <div className="min-w-0 space-y-1 text-sm">
        <p className="font-medium"><bdi>{grant.agent}</bdi></p>
        <p className="text-xs text-muted-foreground"><WorkName work={grant} /> · {grant.ends_at === null ? t('directWithWork') : t('directUntil', { time: moment(grant.ends_at) })}</p>
        <div className="flex flex-wrap items-baseline gap-x-2 text-xs"><span className="text-muted-foreground">{t('directPaths')}</span>
          <PathList label={t('directPaths')} paths={grant.paths} /></div>
      </div>
      <Button type="button" size="sm" variant="outline" aria-label={`${t('withdraw')} · ${grant.agent}`} onClick={onWithdraw}>{t('withdraw')}</Button>
    </li>
  )
}
