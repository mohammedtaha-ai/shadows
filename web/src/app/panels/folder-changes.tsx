// One job: the files of the project's folder that are not committed, each one press from what changed in it.
import { useQuery } from '@tanstack/react-query'
import { cn } from 'cn'
import { ChevronRight } from 'lucide-react'
import { folderGitQuery, type GitChange } from '@/api/code'
import { useMessages } from '@/i18n'
import { panelsMessages } from './messages'

/** Draws nothing until the folder is known to be in a repository: the branch above it says why. */
export function FolderChanges({ projectId, onOpen }: { projectId: string; onOpen: (path: string) => void }) {
  const t = useMessages(panelsMessages)
  const git = useQuery(folderGitQuery(projectId)).data
  if (git?.state !== 'repository') return null
  if (git.changes.length === 0) return <p className="text-sm text-muted-foreground">{t('allCommitted')}</p>
  return (
    <>
      <h3 className="pt-1 text-xs font-medium">{t('notCommitted')}</h3>
      <ul>{git.changes.map(change => <li key={change.path}><Change change={change} onOpen={onOpen} /></li>)}</ul>
      {git.more > 0 && <p className="text-xs text-muted-foreground">{t('moreChanged', { n: git.more })}</p>}
    </>
  )
}

function Change({ change: { path, kind, from }, onOpen }: { change: GitChange; onOpen: (path: string) => void }) {
  const t = useMessages(panelsMessages)
  const at = path.lastIndexOf('/')
  return (
    <button type="button" data-file-row={path} title={path} onClick={() => onOpen(path)}
      className="-mx-2 flex w-[calc(100%+1rem)] items-center gap-2 rounded-lg px-2 py-1.5 text-start outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring">
      <span className="min-w-0 flex-1 text-start">
        <bdi dir="ltr" className="block truncate font-mono text-xs">{path.slice(at + 1)}</bdi>
        {at > 0 && <bdi dir="ltr" className="block truncate font-mono text-2xs text-muted-foreground">{path.slice(0, at)}</bdi>}
        {from !== null && <span className="block truncate text-2xs text-muted-foreground">{t('renamedFrom')} <bdi dir="ltr" className="font-mono">{from}</bdi></span>}
      </span>
      <span className={cn('shrink-0 text-xs', kind === 'conflicted' ? 'font-medium text-destructive-foreground' : 'text-muted-foreground')}>{t(`kind_${kind}`)}</span>
      <ChevronRight aria-hidden className="size-3.5 shrink-0 text-faint-foreground rtl:-scale-x-100" />
    </button>
  )
}
