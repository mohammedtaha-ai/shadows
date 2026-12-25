// One job: the way from a file to what the project knows about it.
import { Link } from '@tanstack/react-router'
import { FileSearch } from 'lucide-react'
import { buttonVariants } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { panelsMessages } from './messages'

/** `icon` leaves the words to the name, where there is no room for them. */
export function WhatForLink({ projectId, path, icon = false }: { projectId: string; path: string; icon?: boolean }) {
  const t = useMessages(panelsMessages)
  return (
    <Link to="/projects/$projectId/state" params={{ projectId }} search={{ view: 'where', topic: path }}
      aria-label={icon ? t('whatFor') : undefined} title={icon ? t('whatFor') : undefined}
      className={icon ? buttonVariants({ variant: 'ghost', size: 'icon-sm' })
        : 'flex shrink-0 items-center gap-1 rounded-md px-1.5 py-1 text-xs text-accent-line hover:bg-muted'}>
      <FileSearch aria-hidden className={icon ? undefined : 'size-3.5'} /> {!icon && t('whatFor')}
    </Link>
  )
}
