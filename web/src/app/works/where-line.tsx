// One job: where an agent writes, in one line, with what that does and does not keep apart one press away.

import { Link } from '@tanstack/react-router'
import { Files, FolderOpen, FolderSync, Info, type LucideIcon } from 'lucide-react'
import { cn } from 'cn'
import type { ReactNode } from 'react'
import type { AttemptMode } from '@/api/work-modes'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { TONE_CLASS } from '../task-state'
import { RuleSentence } from './held-notice'
import { whereMessages } from './where-messages'
import { useWhereWords, type Where } from './where-words'

const ICON: Record<AttemptMode, LucideIcon> = { isolated: Files, autonomous: FolderSync, direct: FolderOpen }
const FROM = { default: 'fromDefault', project: 'fromProject', role: 'fromRole', work: 'fromWork' } as const

/** Why the server holds the agent to something stricter than what was chosen. */
export function StricterReason({ because }: { because: NonNullable<Where['stricter']> }) {
  const t = useMessages(whereMessages)
  if (because.kind === 'policy') return <RuleSentence rule={because.rule} />
  return t(because.kind === 'unreadable_setting' ? 'unreadableSetting' : 'noPermission')
}

export function WhereLine({ where, projectId, folder, before, children }: {
  where: Where
  projectId: string
  /** The work's own folder, for a person who wants to open it. */
  folder?: string
  /** Said before the mode, such as that it is about the next start. */
  before?: string
  /** More that can be done from here. */
  children?: ReactNode
}) {
  const t = useMessages(whereMessages)
  const words = useWhereWords()
  const Icon = ICON[where.mode]
  const direct = where.mode === 'direct'
  const old = direct && where.from === null
  return (
    <span data-where={where.mode} className="inline-flex max-w-full flex-wrap items-center gap-x-1.5 gap-y-0.5 text-xs text-muted-foreground">
      {before !== undefined && <span>{before}</span>}
      <Icon aria-hidden className={cn('size-3.5 shrink-0', direct && TONE_CLASS.attention.text)} />
      <span className={direct ? TONE_CLASS.attention.text : 'text-foreground'}>{words(where)}</span>
      <Popover>
        <PopoverTrigger aria-label={t('more')} title={t('more')}
          className="grid size-6 shrink-0 place-items-center rounded-md outline-none hover:bg-foreground/8 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
          <Info aria-hidden className="size-3.5" />
        </PopoverTrigger>
        <PopoverContent align="start" aria-label={t('more')} className="w-80 max-w-[calc(100vw-2rem)] space-y-2 text-xs leading-relaxed">
          <p className="text-sm font-medium">{words(where)}</p>
          <p>{t(old ? 'beforeAbout' : `${where.mode}About`)}</p>
          {where.from !== null && <p className="text-muted-foreground">{t(FROM[where.from])}.</p>}
          {!direct && <p className="border-t border-border pt-2 text-muted-foreground">{t('notSeparated')}</p>}
          {folder !== undefined && <p className="flex flex-wrap items-center gap-2">
            <span>{t('folder')}</span><bdi dir="ltr" className="min-w-0 font-mono break-all">{folder}</bdi>
            <CopyButton text={folder} size="xs" label={t('copyFolder')} />
          </p>}
          <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'work' }}
            className="block w-fit rounded-sm underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring">{t('settings')}</Link>
        </PopoverContent>
      </Popover>
      {where.stricter != null ? <span className="text-warning">{t('stricter')} <StricterReason because={where.stricter} /></span>
        : where.from !== null && !direct && <span>{t(FROM[where.from])}</span>}
      {children}
    </span>
  )
}
