// One job: what comes into the person's files, shown before the last press.

import type { RefObject } from 'react'
import type { Work, WorkFile } from '@/api/works'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { Sentence } from '../sentence'
import { actionMessages } from './action-messages'
import { DecisionDialog } from './decision-dialog'
import { FileCount, FileKind } from './file-facts'
import { heldMessages } from './held-messages'
import { HeldNotice } from './held-notice'
import { NameList, PathList } from './name-list'
import { Overrule } from './overrule'
import { projectPath } from './project-path'
import { Refusal } from './refusal'
import { refusalMessages } from './refusal-messages'
import type { Accept } from './use-accept'
import type { Checked } from './use-proofs'
import { NamedWork } from './work-name'

/** Core names a branch as Git stores it. */
const branchName = (ref: string) => ref.replace(/^refs\/heads\//, '')

export function AcceptDialog({ work, marked, accept, checked, home, onSendBack }: {
  work: Work
  /** Its task was marked done on the way here, and stays so whatever becomes of the files. */
  marked: boolean
  accept: Accept
  checked: Checked
  home: RefObject<HTMLElement | null>
  /** Opens the words for its agent, with these to start from. */
  onSendBack: (words: string) => void
}) {
  const t = useMessages(actionMessages)
  const words = useMessages(heldMessages)
  const refusals = useMessages(refusalMessages)
  const { offer, held } = accept
  const ready = offer?.kind === 'ready' ? offer.prepared : null
  const stopped = held !== null || accept.unprepared !== null || (accept.refused !== null && ready === null)
  const others = ready?.takes.filter(id => id !== work.id) ?? []
  const { over } = accept
  return (
    <DecisionDialog open={accept.open} title={t('acceptTitle')} about={t(ready === null ? 'acceptNothing' : 'acceptAbout')} wide home={home}
      confirm={ready === null ? undefined : t(over === null ? 'acceptNow' : 'overNow')} confirming={t('accepting')} pending={accept.accepting}
      blocked={over !== null && accept.why.text.trim() === ''}
      onConfirm={over === null ? accept.confirm : accept.overrule} onClose={accept.close}>
      {marked && <p role="status">{t('didDone')}</p>}
      {accept.preparing && <SkeletonContent label={t('preparing')} />}
      {accept.again && ready !== null && <p role="status" className="rounded-lg border border-warning/40 bg-warning/10 p-3">
        {refusals('prepare_again')} {refusals('prepare_againNext')}</p>}
      {offer?.kind === 'conflict' && <div role="alert" className="space-y-2">
        <p>{t(offer.work === work.id ? 'clash' : 'clashOther')}</p>
        {offer.work !== work.id && <p><NamedWork projectId={work.project_id} id={offer.work} /></p>}
        <PathList label={words('filesLabel')} prefix={work.prefix} paths={offer.files} />
        <p className="text-muted-foreground">{t('clashNext')}</p>
        {work.owner.kind === 'task' && <Button type="button" size="sm" variant="outline" onClick={() => {
          accept.close()
          onSendBack(t('clashWords', { files: offer.files.map(path => projectPath(work.prefix, path)).join(', ') }))
        }}>{t('sendBackThese')}</Button>}
      </div>}
      {ready !== null && <>
        {others.length > 0 && <div className="space-y-1.5">
          <p className="font-medium">{t('takes')}</p>
          <NameList label={words('worksLabel')} names={others.map(id => ({ key: id, name: <NamedWork projectId={work.project_id} id={id} /> }))} />
        </div>}
        <ComingFiles files={ready.files} prefix={work.prefix} />
        {over !== null ? <Overrule over={over} text={accept.why.text} busy={accept.accepting} onText={accept.why.write} onCheckAgain={accept.confirm} />
          : <p>{t(checked === 'none' && others.length === 0 ? 'noChecks'
            : checked === 'other_files' ? 'checkHand' : ready.tree !== work.result_tree ? 'checkAgain' : checked === 'all_passed' ? 'checkedAlready' : 'checkFirst')}</p>}
        <p className="text-xs text-muted-foreground"><Sentence text={t('branch')} values={{ branch: branchName(ready.branch) }} /></p>
      </>}
      {held !== null && <HeldNotice work={work} reason={held} alert />}
      <Refusal projectId={work.project_id} prefix={work.prefix} error={accept.refused ?? accept.unprepared} />
      {stopped && !accept.preparing && <div><Button type="button" size="sm" variant="outline" onClick={accept.retry}>{t('again')}</Button></div>}
    </DecisionDialog>
  )
}

function ComingFiles({ files, prefix }: { files: readonly WorkFile[]; prefix: string }) {
  const t = useMessages(actionMessages)
  return (
    <div className="space-y-1.5">
      <p className="font-medium">{t('comesIn')}</p>
      <NameList label={t('comesIn')} names={files.map(file => ({ key: file.path, name: (
        <span className="flex items-baseline gap-2">
          <FileKind change={file.change} />
          <bdi dir="ltr" className="min-w-0 font-mono break-all">{projectPath(prefix, file.path)}</bdi>
          <FileCount file={file} />
        </span>
      ) }))} />
    </div>
  )
}
