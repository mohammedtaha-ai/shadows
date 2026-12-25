// One job: how much care a task gets and why, in one line, with the person's own choice of another.

import { ChevronDown, Info, Scale, ShieldAlert } from 'lucide-react'
import { cn } from 'cn'
import { Fragment } from 'react'
import { taskLabel } from '@/api/task-label'
import type { WorkCare } from '@/api/runs'
import type { TaskTier } from '@/api/workflows'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { taskCareMessages } from './task-care-messages'

type Tier = TaskTier['tier']
type Reason = TaskTier['reasons'][number]
type Word = keyof typeof taskCareMessages.en

/** What a tier is for, the least first. */
const WHEN = { words: 'whenWords', ordinary: 'whenOrdinary', shared: 'whenShared', guarded: 'whenGuarded' } as const satisfies Record<Tier, Word>
const TIERS = Object.keys(WHEN) as Tier[]
const WHY = {
  only_words: 'onlyWords', sensitive: 'sensitive', agent_instructions: 'agentInstructions', stored_data: 'storedData',
  access: 'access', money: 'money', dependencies: 'dependencies', api_contract: 'apiContract',
  whole_project: 'wholeProject', used_by_task: 'usedByTask', asked: 'asked', removed: 'removed',
} as const satisfies Record<Reason['rule'], Word>
/** No tier: the person leaves it to what the files say. */
const FILES = 'files'

export function TaskCare({ care, work, pending, error, choose }: {
  care: TaskTier
  /** The same care with what the work really changed; undefined until it was read. */
  work?: WorkCare
  pending: boolean
  error: Error | null
  /** Left out where nothing can be chosen any more. */
  choose?: (tier: Tier | null) => void
}) {
  const t = useMessages(taskCareMessages)
  const raised = work !== undefined && work.raised_from !== null ? work : undefined
  const { computed, chosen } = care
  const { tier, reasons } = raised ?? care
  // Core keeps naming a lower choice that the danger outgrew.
  const ended = chosen !== null && chosen !== tier
  const yours = chosen !== null && !ended
  // A rule a newer Core knows and this page does not.
  const say = (rule: Reason['rule']) => rule in WHY ? t(WHY[rule]) : rule
  const rules = [...new Set(reasons.map(reason => reason.rule))]
  const why = rules[0] !== undefined ? say(rules[0]) : t(raised === undefined ? 'nothing' : 'moreThanWords')
  const paths = [...new Set(reasons.flatMap(reason => reason.path ?? []))]
  const Icon = tier === 'guarded' ? ShieldAlert : Scale
  return (
    <div data-care={tier} className="text-xs text-muted-foreground">
      <p className="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
        <Icon aria-hidden className={cn('size-3.5 shrink-0', tier === 'guarded' && 'text-warning')} />
        <span className="text-foreground">{t('line', { care: t(tier), why: yours ? t('yours') : why })}</span>
        {yours && computed !== tier && <span>{t('filesAsk', { care: t(computed) })}</span>}
        <Popover>
          <PopoverTrigger aria-label={t('why')} title={t('why')}
            className="grid size-6 shrink-0 place-items-center rounded-md outline-none hover:bg-foreground/8 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
            <Info aria-hidden className="size-3.5" />
          </PopoverTrigger>
          <PopoverContent align="start" aria-label={t('why')} className="w-80 max-w-[calc(100vw-2rem)] space-y-2 text-xs leading-relaxed">
            <p className="text-sm font-medium">{t(raised === undefined ? computed : tier)}</p>
            {rules.length === 0 ? <p>{why}</p> : (
              <ul className="space-y-1.5">
                {rules.map(rule => <li key={rule}>
                  {say(rule)}
                  {reasons.filter(reason => reason.rule === rule).map(({ path, task }) => {
                    const what = path ?? (task == null ? null : taskLabel(task))
                    return what !== null && <span key={what} className="block font-mono text-2xs break-all text-muted-foreground"><Ltr>{what}</Ltr></span>
                  })}
                </li>)}
              </ul>
            )}
            <p className="border-t border-border pt-2 text-muted-foreground">{t('about')}</p>
          </PopoverContent>
        </Popover>
        {choose !== undefined && <DropdownMenu>
          <DropdownMenuTrigger aria-label={t('changeCare')} disabled={pending}
            className="inline-flex items-center gap-0.5 rounded-sm underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50">
            {t('change')}<ChevronDown aria-hidden className="size-3" />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="max-w-[calc(100vw-2rem)]">
            <DropdownMenuGroup>
              <DropdownMenuLabel>{t('changeCare')}</DropdownMenuLabel>
              {/* A choice that ended marks nothing, so the same one can be made again. */}
              <DropdownMenuRadioGroup value={ended ? null : chosen ?? FILES}
                onValueChange={(value: string) => { choose(value === FILES ? null : value as Tier) }}>
                <Option value={FILES} name={t('asFiles')} note={t(computed)} />
                {TIERS.map(one => <Option key={one} value={one} name={t(one)} note={t(WHEN[one])} />)}
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>}
      </p>
      {raised?.raised_from != null && <p data-care-raised className="mt-0.5 text-warning">
        {t(chosen === raised.raised_from ? 'raisedOverYours' : 'raised', { care: t(raised.raised_from) })}
        {paths.length > 0 && <>{' '}{t('lookAt')}{' '}{paths.map((path, at) => <Fragment key={path}>
          {at > 0 && t('listComma')}<span className="font-mono break-all"><Ltr>{path}</Ltr></span>
        </Fragment>)}</>}
      </p>}
      {ended && raised === undefined && <p className="mt-0.5 text-warning">{t('ended', { care: t(chosen) })}</p>}
      {error !== null && <div className="mt-1"><ErrorLine error={error} /></div>}
    </div>
  )
}

function Option({ value, name, note }: { value: string; name: string; note: string }) {
  return (
    <DropdownMenuRadioItem value={value}>
      <span className="flex flex-col"><span>{name}</span><span className="text-xs text-muted-foreground">{note}</span></span>
    </DropdownMenuRadioItem>
  )
}
