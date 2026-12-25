// One job: one file of the project open in a pane: read, changed, compared, saved.
import { cn } from 'cn'
import { ArrowLeft, Save, TriangleAlert } from 'lucide-react'
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { uncertain } from '@/api/error'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { Ltr, useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { storedFlag } from '../stored-flag'
import { SystemWords } from '../system-words'
import { CLASH_WORDS, ClashView } from './clash-view'
import { ExternalEditor } from './external-editor'
import { FileChanges } from './file-changes'
import { editorMessages } from './messages'
import { TextBox, type TextPlace } from './text-box'
import { useProjectFile } from './use-project-file'
import { WhatStandsThere } from './what-stands-there'

export type FileView = 'text' | 'changes' | 'clash'

export interface OpenFile {
  readonly path: string
  readonly line?: number
  readonly view?: FileView
  /** When it was opened: the same place opened again is gone to again. */
  readonly at: number
}

/** The person saved here once, so they were told what a save does. */
const savedBefore = storedFlag('shadows.editor.saved', false)
/** A finger asked to see the file; the keyboard that a focused box raises would cover it. */
const byTouch = () => window.matchMedia?.('(pointer: coarse)').matches === true

/** Give it a key of its project, its path and `at`: nothing of one file may stay for the next. */
export function FilePane({ projectId, directory, open, arrived, onView, onClose, onFolder, children }: {
  projectId: string
  directory: string
  open: OpenFile
  /** The person opened it a moment ago, so the keyboard goes to it. */
  arrived: boolean
  onView: (view: FileView) => void
  onClose: () => void
  onFolder: (path: string) => void
  /** More that can be done with the file, beside its name. */
  children?: ReactNode
}) {
  const t = useMessages(editorMessages)
  const pane = useRef<HTMLElement>(null)
  const it = useProjectFile(projectId, open.path, () => {
    // The text goes from the page to show both, and the keyboard with it.
    if (pane.current?.contains(document.activeElement) === true) pane.current.focus()
    onView('clash')
  })
  const { read, file, path, edit, clash, text, save } = it
  const [place, setPlace] = useState<TextPlace>({ line: open.line, focus: arrived && !byTouch() })
  const [line, setLine] = useState(open.line ?? 1)
  const view: FileView = open.view === 'clash' && clash === null ? 'text' : open.view ?? 'text'
  const told = savedBefore.useValue()
  const [first] = useState(!told)
  const saved = save.data?.outcome === 'saved'
  useEffect(() => { if (saved) savedBefore.set(true) }, [saved])
  // The text takes the keyboard when it is drawn; until then, and where there is none, the pane holds it.
  useEffect(() => { if (arrived && !pane.current!.contains(document.activeElement)) pane.current!.focus() }, [arrived])

  const show = (next: FileView) => { setPlace({ line, focus: false }); onView(next) }
  /** For a control that goes when it is pressed: the pane holds the keyboard until the text is drawn. */
  const toText = () => { pane.current!.focus(); setPlace({ line, focus: !byTouch() }) }
  const keyDown = (event: KeyboardEvent<HTMLElement>) => {
    // A menu of this pane is drawn elsewhere on the page, and its keys are its own.
    if (!event.currentTarget.contains(event.target as Node) || event.defaultPrevented) return
    if (event.key === 'Escape') onClose()
    else if (event.code === 'KeyS' && (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey) it.press()
    else return
    event.preventDefault()
    event.stopPropagation()
  }

  const at = path.lastIndexOf('/')
  const refused = save.data?.outcome === 'not_saved' && edit !== null && save.variables?.text === edit.text ? save.data : null
  const lost = save.error !== null && uncertain(save.error)
  const readOnly = edit === null && file?.state === 'text' && file.read_only
  const status = save.isPending ? t('saving')
    : edit !== null ? t(!it.kept ? 'notKept' : edit.base === null && file?.state === 'missing' ? 'unsavedNew' : 'unsaved')
      : saved ? t(first ? 'savedFirst' : 'saved') : null

  return (
    <section ref={pane} tabIndex={-1} aria-label={t('file', { path })} data-open-file={path} onKeyDown={keyDown} className="flex min-h-0 flex-1 flex-col outline-none">
      <header className="flex items-center gap-1 border-b border-border/70 px-2 py-1.5">
        <Button variant="ghost" size="icon-sm" aria-label={t('close')} title={t('close')} onClick={onClose}><ArrowLeft aria-hidden className="rtl:-scale-x-100" /></Button>
        <h2 className="min-w-0 flex-1 px-1 leading-tight" title={path}>
          <span className="block truncate text-start text-sm font-medium"><Ltr>{path.slice(at + 1)}</Ltr></span>
          {at > 0 && <span className="block truncate text-start font-mono text-2xs text-muted-foreground"><Ltr>{path.slice(0, at)}</Ltr></span>}
        </h2>
        {children}
        <CopyButton text={path} size="icon-sm" label={t('copyPath')} />
        {file?.state !== 'missing' && <ExternalEditor directory={directory} path={path} line={line} />}
      </header>
      <div className="flex flex-wrap items-center gap-2 px-3 py-2">
        <div role="group" aria-label={t('views')} className="flex min-w-0 flex-wrap gap-0.5 rounded-lg bg-muted/60 p-0.5">
          {(['text', 'changes', ...clash === null ? [] : ['clash' as const]] as const).map(one => (
            <button key={one} type="button" aria-pressed={view === one} onClick={() => show(one)}
              className={cn('rounded-md px-2.5 py-1 text-xs font-medium text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring',
                view === one && 'bg-background text-foreground shadow-xs')}>{t(one)}</button>
          ))}
        </div>
        {text !== null && !readOnly && <Button size="sm" className="ms-auto aria-disabled:opacity-50" focusableWhenDisabled disabled={edit === null || save.isPending}
          aria-keyshortcuts="Control+S" title={`${t('save')} · Ctrl+S`} onClick={it.press}><Save aria-hidden />{t('save')}</Button>}
      </div>

      <div className="space-y-2 px-3 empty:hidden [&>*]:mb-2">
        {!read.isPending && <ReadLine read={read} reading={t('reading')} unread={t('unreadFile')} />}
        {clash !== null && view !== 'clash' && <Notice alert>
          <p>{t(CLASH_WORDS[clash.kind])}{file?.state === 'unreadable' && ` ${t(`is_${file.reason}`)}`}</p>
          <button type="button" className={LINK} onClick={() => { pane.current!.focus(); show('clash') }}>{t('seeBoth')}</button>
        </Notice>}
        {refused !== null && <Notice alert>
          <p><b className="font-medium">{t('notSaved')}</b> {t(`why_${refused.reason}`)}</p>
          <SystemWords message={refused.message} />
        </Notice>}
        {save.error !== null && edit !== null && (lost ? <Notice alert><p>{t('unknown')}</p></Notice> : <ErrorLine error={save.error} />)}
        {it.aside.length > 0 && <Notice>
          <p>{t('asideMine')}</p>
          <span className="flex gap-3">
            <button type="button" className={LINK} onClick={() => { it.bringBack(); show('text'); toText() }}>{t('bringBack')}</button>
            <button type="button" className={LINK} onClick={() => { it.dropAside(); toText() }}>{t('dropIt')}</button>
          </span>
        </Notice>}
        {readOnly && <p className="text-xs text-muted-foreground">{t('readOnly')} {t('ownEditor')}</p>}
      </div>

      {view === 'clash' && clash !== null && edit !== null
        ? <ClashView path={path} clash={clash} mine={edit.text} saving={save.isPending} onGoOn={() => { show('text'); toText() }}
            onTake={() => { it.setAside(); show('text'); toText() }} onPut={() => { toText(); it.putOver() }} />
        : view === 'changes'
          ? <FileChanges projectId={projectId} path={path} saved={file?.state === 'text' ? file.text : ''} unsaved={edit?.text ?? null} />
          : text !== null
            ? <TextBox path={path} value={text} readOnly={readOnly} place={place} onChange={it.type} onLine={setLine} />
            : file !== undefined && file.state !== 'text'
              ? <WhatStandsThere file={file} onMake={() => { toText(); it.make() }} onFolder={() => onFolder(path)} onRetry={() => void read.refetch()} />
              : read.isPending && <SkeletonContent label={t('reading')} className="p-4" />}

      <footer className="flex min-h-8 shrink-0 flex-wrap items-center gap-x-3 gap-y-1 px-3 py-1.5 text-xs text-muted-foreground">
        <p role="status" className={cn('min-w-0', edit !== null && 'text-warning', saved && edit === null && 'text-success')}>{status}</p>
        {edit !== null && clash === null && !save.isPending && <button type="button" className={cn(LINK, 'ms-auto')} onClick={() => { it.setAside(); toText() }}>{t('letGo')}</button>}
        {!told && !saved && text !== null && !readOnly && <p className="basis-full">{t('noCommit')}</p>}
      </footer>
    </section>
  )
}

const LINK = 'rounded-sm font-medium text-foreground underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring'

function Notice({ alert = false, children }: { alert?: boolean; children: ReactNode }) {
  return (
    <div role={alert ? 'alert' : undefined} className={cn('flex gap-2 rounded-lg border px-3 py-2 text-xs', alert ? 'border-warning/50' : 'border-border')}>
      {alert && <TriangleAlert aria-hidden className="mt-px size-3.5 shrink-0 text-warning" />}
      <div className="min-w-0 flex-1 space-y-1.5">{children}</div>
    </div>
  )
}
