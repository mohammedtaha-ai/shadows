// One job: the frame every Analysis & Design and Plan page sits in: its name, what it is for, and,
// while the sidebar is away, the way to its neighbours.
import { useQuery } from '@tanstack/react-query'
import { cn } from 'cn'
import { Link } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { intakeQuery } from '@/api/intake'
import { matters } from '@/app/intake/words'
import { useSidebarShown } from '@/app/shell/sidebar-context'
import { pageById } from './pages'

export function ProjectPageFrame({ projectId, page: id, actions, children }: {
  projectId: string; page: string; actions?: ReactNode; children: ReactNode
}) {
  const { page, group } = pageById(id)
  const sidebarShown = useSidebarShown()
  const intake = matters(useQuery(intakeQuery(projectId)).data)
  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-5xl space-y-6 px-4 py-6 sm:px-8 sm:py-8">
        {!sidebarShown && (
          <nav aria-label={group.label} className="-mx-4 flex gap-1 overflow-x-auto px-4 pb-1 sm:-mx-8 sm:px-8">
            {group.pages.filter(entry => entry.id !== 'intake' || intake || id === 'intake').map(entry => (
              <Link key={entry.id} to={entry.address.to} params={{ projectId }} search={entry.address.search as never}
                aria-current={entry.id === id ? 'page' : undefined}
                className={cn('shrink-0 rounded-full border px-3 py-1.5 text-xs font-medium transition-colors',
                  entry.id === id ? 'border-accent-line/50 bg-accent text-accent-foreground'
                    : 'border-border text-muted-foreground hover:text-foreground')}>
                {entry.label}
              </Link>
            ))}
          </nav>
        )}
        <header className="flex flex-wrap items-end justify-between gap-3">
          <div className="min-w-0 space-y-1">
            <h1 className="text-xl font-semibold tracking-tight">{page.label}</h1>
            <p className="max-w-2xl text-sm text-muted-foreground">{page.about}</p>
          </div>
          {actions}
        </header>
        {children}
      </div>
    </div>
  )
}
