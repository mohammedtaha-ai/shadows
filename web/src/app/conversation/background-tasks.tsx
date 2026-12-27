// One job: the open session's background tasks, each running one with its own stop.

import { tr } from '@/i18n'
import { useEffect, useState } from 'react'
import { stopTask } from '@/api/sessions'
import { Button } from '@/components/ui/button'
import { Panel } from '@/components/ui/panel'
import type { BackgroundTask } from '@/stream'
import { ErrorLine } from '../error-line'

export function BackgroundTasks({ threadId, tasks }: { threadId: string; tasks: readonly BackgroundTask[] }) {
  const [now, setNow] = useState(() => Date.now())
  const [pending, setPending] = useState<readonly string[]>([])
  const [error, setError] = useState<Error | null>(null)
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [])
  // The stream's next `tasks` frame is what marks the task stopped.
  const stop = async (id: string) => {
    setPending(previous => [...previous, id])
    setError(null)
    try {
      await stopTask(threadId, id)
    } catch (e) {
      setError(e instanceof Error ? e : new Error(String(e)))
    } finally {
      setPending(previous => previous.filter(value => value !== id))
    }
  }
  const running = tasks.filter(task => task.state === 'running')
  const finished = tasks.filter(task => task.state !== 'running')
  const item = (task: BackgroundTask) => {
    const title = task.name || task.description
    const seconds = Math.max(0, Math.floor(((task.ended_at ?? now) - task.started_at) / 1000))
    const stopping = pending.includes(task.id)
    return <li key={task.id}>
      <Panel tone="inset" size="sm">
        <p dir="auto" className="text-sm text-foreground">{title}</p>
        <p className="text-xs text-muted-foreground">{task.state} · {Math.floor(seconds / 60)}m {seconds % 60}s</p>
        {task.summary && <p dir="auto" className="text-xs text-muted-foreground">{task.summary}</p>}
        {task.state === 'running' && task.can_stop && (
          <Button type="button" variant="outline" size="xs" className="mt-2" disabled={stopping}
            aria-label={tr('conversation.stop3', { title })} onClick={() => void stop(task.id)}>
            {stopping ? tr('conversation.stopping') : tr('conversation.stop2')}
          </Button>
        )}
      </Panel>
    </li>
  }
  return <div className="space-y-3">
    {error && <ErrorLine error={error} />}
    {running.length > 0 && <section aria-label={tr('conversation.running')}>
      <h4 className="mb-1.5 text-2xs font-medium text-faint-foreground">{tr('conversation.running')}</h4>
      <ul className="space-y-1.5">{running.map(item)}</ul>
    </section>}
    {finished.length > 0 && <section aria-label={tr('conversation.finished')}>
      <h4 className="mb-1.5 text-2xs font-medium text-faint-foreground">{tr('conversation.finished')}</h4>
      <ul className="space-y-1.5">{finished.map(item)}</ul>
    </section>}
  </div>
}
