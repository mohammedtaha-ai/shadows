// One job: where the project's folder stands in git: its branch, how far it is from the server's, what is under way.
import { useQuery } from '@tanstack/react-query'
import { GitBranch, GitCommitHorizontal, TriangleAlert } from 'lucide-react'
import type { ReactNode } from 'react'
import { type FolderGit, folderGitQuery } from '@/api/code'
import { Ltr, useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { Sentence } from '../sentence'
import { SystemWords } from '../system-words'
import { panelsMessages } from './messages'

type Repository = Extract<FolderGit, { state: 'repository' }>

/** One line or a few. It reads for itself, so any page of a project can draw it. */
export function FolderBranch({ projectId }: { projectId: string }) {
  const t = useMessages(panelsMessages)
  const read = useQuery(folderGitQuery(projectId))
  const git = read.data
  return (
    <div className="space-y-1.5 text-sm">
      <ReadLine read={read} reading={t('readingGit')} unread={t('git_unread')} />
      {git?.state === 'no_folder' && <p className="text-muted-foreground">{t('git_no_folder')}</p>}
      {git?.state === 'no_repository' && <p className="text-muted-foreground">{t('git_no_repository')}</p>}
      {git?.state === 'unread' && <div role="alert" className="space-y-1.5">
        <Warned>{t('git_unread')} {t(`git_${git.reason}`)}</Warned>
        <SystemWords message={git.message} />
      </div>}
      {git?.state === 'repository' && <Standing git={git} />}
    </div>
  )
}

const Warned = ({ children }: { children: ReactNode }) => (
  <p className="flex items-start gap-1.5"><TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0 text-warning" /><span className="min-w-0">{children}</span></p>
)

function Standing({ git }: { git: Repository }) {
  const t = useMessages(panelsMessages)
  const { branch, commit, upstream } = git
  return (
    <>
      <p className="flex items-start gap-1.5">
        {branch === null ? <GitCommitHorizontal aria-hidden className="mt-0.5 size-4 shrink-0 text-accent-line" /> : <GitBranch aria-hidden className="mt-0.5 size-4 shrink-0 text-accent-line" />}
        <span className="min-w-0 break-words">
          {branch === null ? t('commitAlone') : <><span className="sr-only">{t('branch')} </span><b className="font-mono text-[0.8125rem] font-medium"><Ltr>{branch}</Ltr></b></>}
          {commit === null ? <span className="text-muted-foreground"> · {t('noCommitYet')}</span>
            : <span className="font-mono text-xs text-muted-foreground"> · <Ltr>{commit.slice(0, 8)}</Ltr></span>}
        </span>
      </p>
      {branch !== null && <p className="text-xs text-muted-foreground"><Distance upstream={upstream} /></p>}
      {git.under_way !== null && <Warned>{t(`way_${git.under_way}`)}</Warned>}
      {git.subfolder !== null && <p className="text-xs text-muted-foreground"><Sentence text={t('subfolder')} values={{ folder: git.subfolder }} /></p>}
    </>
  )
}

function Distance({ upstream }: { upstream: Repository['upstream'] }) {
  const t = useMessages(panelsMessages)
  if (upstream === null) return t('noUpstream')
  const { name, ahead, behind } = upstream
  if (ahead === null || behind === null) return <Sentence text={t('upstreamGone')} values={{ upstream: name }} />
  const words = ahead === 0 && behind === 0 ? 'level' : behind === 0 ? 'ahead' : ahead === 0 ? 'behind' : 'apart'
  return <Sentence text={t(words)} values={{ upstream: name, ahead, behind }} />
}
