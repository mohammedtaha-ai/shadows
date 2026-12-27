// One job: the project's commands as they stand now, and the shells left open.
import { Rich, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { MonitorPlay, SquareTerminal } from 'lucide-react'
import { environmentQuery, SETUP } from '@/api/environment'
import { terminalsQuery } from '@/api/terminals'
import { RunAddress, RunControls, RunState } from '@/app/environment'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useEnvironment } from '@/stream'
import { ErrorLine } from '../../error-line'
import { usePanels } from '../panels-context'
import { type Folds, Quiet, quietLink, Rows, rowButton, Section } from './section'

export function EnvironmentSection({ projectId, folds }: { projectId: string; folds: Folds }) {
  const { open } = usePanels()
  const environment = useQuery(environmentQuery(projectId))
  const terminals = useQuery(terminalsQuery(projectId)).data ?? []
  const live = useEnvironment(projectId)
  const data = environment.data
  const script = data?.content.setup?.[data.platform as 'linux' | 'macos' | 'windows']
  const commands = [
    ...(data?.content.commands ?? []).map(({ id, name }) => ({ id, name })),
    ...(script ? [{ id: SETUP, name: tr('panels.setup') }] : []),
  ]
  const running = commands.filter(command => live.runs[command.id]?.state === 'running').length
  return (
    <Section id="environment" title={tr('panels.environment')} icon={MonitorPlay} folds={folds} holds={commands.length > 0 || terminals.length > 0}
      summary={running > 0 ? <span className="text-success">{tr('panels.running', { running })}</span> : commands.length > 0 ? tr('panels.nothingRunning') : undefined}>
      {environment.isPending && <SkeletonContent label={tr('panels.readingTheEnvironment')} className="p-3" />}
      {environment.isError && <div className="p-3"><ErrorLine error={environment.error} onRetry={() => void environment.refetch()} /></div>}
      <Rows>
        {commands.map(({ id, name }) => {
          const run = live.runs[id]
          const last = live.lines[id]?.findLast(line => line.trim() !== '')
          return (
            <li key={id} className="space-y-1 px-3 py-2">
              <div className="flex items-center gap-2">
                <button type="button" aria-label={tr('panels.showOutput', { name })} onClick={() => open('run', { command: id })}
                  className="min-w-0 flex-1 rounded-md text-start outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring/50">
                  <bdi className="block truncate text-[13px] font-medium">{name}</bdi>
                </button>
                <RunControls projectId={projectId} command={id} name={name} run={run} />
              </div>
              {run !== undefined && <div className="flex flex-wrap items-center gap-x-3 gap-y-1"><RunState run={run} /><RunAddress run={run} /></div>}
              {last !== undefined && <p dir="ltr" title={last} className="truncate rounded-md bg-muted/50 px-2 py-1 font-mono text-2xs text-muted-foreground">{last}</p>}
            </li>
          )
        })}
        {terminals.length > 0 && <li>
          <button type="button" onClick={() => open('terminal')} className={rowButton}>
            <SquareTerminal aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            <span className="min-w-0 flex-1 truncate text-[13px]">{terminals.length === 1 ? tr('panels.n1TerminalOpen') : tr('panels.terminalsOpen', { count: terminals.length })}</span>
          </button>
        </li>}
      </Rows>
      {data !== undefined && commands.length === 0 && <Quiet>
        <Rich text="panels.noCommandsYetAddOne" parts={{ link: <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'environment' }} className={quietLink} /> }} />
      </Quiet>}
    </Section>
  )
}
