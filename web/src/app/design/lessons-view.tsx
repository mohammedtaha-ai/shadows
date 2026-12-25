// One job: what the project's stopped tasks taught it, each to be corrected or removed.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { type ReactNode, useEffect, useId, useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { correctLesson, invalidateLessons, type Lesson, lessonsQuery, removeLesson } from '@/api/lessons'
import { ReplyText } from '@/app/conversation'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent } from '@/components/ui/dialog'
import { useMessages } from '@/i18n'
import { ConfirmPanel } from '../confirm-panel'
import { ErrorLine } from '../error-line'
import { FilePath } from '../file-path'
import { Nothing, Rows } from '../home/section'
import { useMoment } from '../moment'
import { ReadLine } from '../read-line'
import { lessonMessages } from './lesson-messages'

/** Core's bound on the person's words. */
const MOST = 2_000

export function LessonsView({ projectId }: { projectId: string }) {
  const t = useMessages(lessonMessages)
  const lessons = useQuery(lessonsQuery(projectId))
  const client = useQueryClient()
  const home = useRef<HTMLElement>(null)
  const [asking, setAsking] = useState<Lesson | null>(null)
  const [removed, setRemoved] = useState(false)
  const attempt = useRef<Attempt | null>(null)
  const remove = useMutation({
    retry: false,
    mutationFn: (task: string) => {
      attempt.current = attemptFor(attempt.current, { remove: task })
      return removeLesson(projectId, task, attempt.current.commandId)
    },
    onSuccess: async () => {
      attempt.current = null
      await invalidateLessons(client, projectId)
      setRemoved(true)
      setAsking(null)
    },
  })
  const ask = (lesson: Lesson) => { setRemoved(false); remove.reset(); setAsking(lesson) }
  return (
    <section ref={home} tabIndex={-1} aria-label={t('lessons')} className="space-y-3 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">
      <div className="space-y-1">
        <h2 className="text-sm font-semibold">{t('lessons')}</h2>
        <p className="max-w-2xl text-xs text-muted-foreground">{t('lessonsAbout')}</p>
      </div>
      <ReadLine read={lessons} unread={t('lessonsUnread')} />
      {lessons.data?.length === 0 && <Nothing>{t('noLessons')}</Nothing>}
      {lessons.data !== undefined && lessons.data.length > 0 && <Rows>
        {lessons.data.map(lesson => <LessonRow key={lesson.task_id} projectId={projectId} lesson={lesson} onRemove={() => ask(lesson)} />)}
      </Rows>}
      <p role="status" className="text-xs text-muted-foreground empty:hidden">{removed && t('removed')}</p>
      <Dialog open={asking !== null} onOpenChange={next => { if (!next) setAsking(null) }}>
        {/* The row whose button opened the question goes away with it. */}
        <DialogContent finalFocus={() => remove.isSuccess ? home.current : true}>
          <ConfirmPanel presentation={{ kind: 'dialog' }} question={t('removeTitle')}
            description={<><bdi>{asking?.task_title}</bdi><br />{t('removeAbout')}</>}
            error={remove.error} confirmLabel={t('remove')} pendingLabel={t('removing')} pending={remove.isPending}
            onConfirm={() => { if (asking !== null) remove.mutate(asking.task_id) }} />
        </DialogContent>
      </Dialog>
    </section>
  )
}

function LessonRow({ projectId, lesson, onRemove }: { projectId: string; lesson: Lesson; onRemove: () => void }) {
  const t = useMessages(lessonMessages)
  const moment = useMoment()
  const [editing, setEditing] = useState(false)
  const [saved, setSaved] = useState(false)
  const correct = useRef<HTMLButtonElement>(null)
  const was = useRef(false)
  useEffect(() => {
    if (was.current && !editing) correct.current?.focus()
    was.current = editing
  }, [editing])
  const title = lesson.task_title
  const { corrected } = lesson
  return (
    <li className="space-y-2 px-4 py-3">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0 flex-1 basis-56 space-y-0.5">
          <h3 dir="auto" className="text-start text-sm font-medium break-words">{title}</h3>
          <p className="text-xs text-muted-foreground">
            <Link to="/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task"
              params={{ projectId, workflowId: lesson.workflow_id, version: String(lesson.version), task: String(lesson.task) }}
              className="rounded-sm underline decoration-current/40 underline-offset-2 outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
              {t('lessonOf', { plan: lesson.plan_title, version: lesson.version, task: lesson.task })}
            </Link>
            {' · '}<bdi>{moment(lesson.recorded_at)}</bdi>
          </p>
        </div>
        <div className="flex shrink-0 gap-1">
          <Button ref={correct} type="button" size="sm" variant="ghost" disabled={editing} aria-label={t('correctNamed', { title })}
            onClick={() => { setSaved(false); setEditing(true) }}>{t('correct')}</Button>
          <Button type="button" size="sm" variant="ghost" disabled={editing} aria-label={t('removeNamed', { title })}
            onClick={onRemove}>{t('remove')}</Button>
        </div>
      </div>
      {editing
        ? <Correction projectId={projectId} lesson={lesson} onClose={written => { setSaved(written); setEditing(false) }} />
        : corrected === null ? <PlannersWords lesson={lesson} />
          : <>
            <Said label={t('yours')} aside={moment(corrected.said_at)}><ReplyText text={corrected.words} /></Said>
            <details className="text-sm text-muted-foreground">
              <summary className="cursor-pointer text-xs font-medium hover:text-foreground">{t('before')}</summary>
              <div className="space-y-2 pt-1.5"><PlannersWords lesson={lesson} /></div>
            </details>
          </>}
      {saved && <p role="status" className="text-xs text-muted-foreground">{t('saved')}</p>}
      <Files lesson={lesson} />
    </li>
  )
}

function PlannersWords({ lesson }: { lesson: Lesson }) {
  const t = useMessages(lessonMessages)
  const { stopped_by, plan_should_have_said, missing } = lesson
  if (stopped_by !== null || plan_should_have_said !== null) return <>
    {stopped_by !== null && <Said label={t('stoppedBy')}><ReplyText text={stopped_by} /></Said>}
    {plan_should_have_said !== null && <Said label={t('shouldHaveSaid')}><ReplyText text={plan_should_have_said} /></Said>}
  </>
  return <>
    <p className="text-xs text-muted-foreground">{t('nothingSaid')}</p>
    {missing.length > 0 && <Said label={t('missing')}>
      <ul className="list-disc space-y-1 ps-5">{missing.map((words, index) => <li key={index} dir="auto">{words}</li>)}</ul>
    </Said>}
  </>
}

function Said({ label, aside, children }: { label: string; aside?: string; children: ReactNode }) {
  return (
    <div className="space-y-0.5 text-sm">
      <p className="text-xs font-medium text-muted-foreground">{label}{aside !== undefined && <> · <bdi className="font-normal">{aside}</bdi></>}</p>
      {children}
    </div>
  )
}

function Files({ lesson }: { lesson: Lesson }) {
  const t = useMessages(lessonMessages)
  const changed = lesson.files_changed
  if (lesson.files.length > 0 && changed !== null && changed.length > 0) return (
    <p className="text-xs text-warning">
      {t('filesChanged')}{' '}
      {changed.map((path, index) => <span key={path}>{index > 0 && ' · '}<FilePath path={path} className="font-mono [overflow-wrap:anywhere]" /></span>)}
    </p>
  )
  return <p className="text-xs text-muted-foreground">
    {t(lesson.files.length === 0 ? 'filesUnknown' : changed === null ? 'filesUnread' : 'filesSame')}
  </p>
}

function Correction({ projectId, lesson, onClose }: { projectId: string; lesson: Lesson; onClose: (written: boolean) => void }) {
  const t = useMessages(lessonMessages)
  const client = useQueryClient()
  const note = useId()
  const field = useRef<HTMLTextAreaElement>(null)
  const [words, setWords] = useState(lesson.corrected?.words
    ?? [lesson.stopped_by, lesson.plan_should_have_said].filter(text => text !== null).join('\n\n'))
  const attempt = useRef<Attempt | null>(null)
  useEffect(() => { field.current?.focus() }, [])
  const save = useMutation({
    retry: false,
    mutationFn: (sent: string) => {
      attempt.current = attemptFor(attempt.current, { task: lesson.task_id, words: sent })
      return correctLesson(projectId, lesson.task_id, sent, attempt.current.commandId)
    },
    onSuccess: async () => {
      attempt.current = null
      await invalidateLessons(client, projectId)
      onClose(true)
    },
  })
  const over = [...words.trim()].length - MOST
  return (
    <form className="space-y-2" onSubmit={event => {
      event.preventDefault()
      if (!save.isPending) save.mutate(words.trim())
    }}>
      <textarea ref={field} dir="auto" rows={4} aria-label={t('words', { title: lesson.task_title })} aria-describedby={note}
        value={words} readOnly={save.isPending} onChange={event => setWords(event.target.value)}
        className="block w-full resize-y rounded-lg border border-input bg-input-background px-2.5 py-1.5 text-sm text-foreground" />
      <p id={note} className="text-xs text-muted-foreground">{t('wordsNote')}</p>
      {over > 0 && <p role="status" className="text-xs text-warning">{t('tooLong', { over })}</p>}
      {save.error !== null && <ErrorLine error={save.error} />}
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={save.isPending || words.trim() === '' || over > 0}>{save.isPending ? t('saving') : t('save')}</Button>
        <Button type="button" size="sm" variant="outline" disabled={save.isPending} onClick={() => onClose(false)}>{t('cancel')}</Button>
      </div>
    </form>
  )
}
