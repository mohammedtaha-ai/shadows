// One job: what a library item was really tried with on this computer, and trying it now.
import { queryOptions } from '@tanstack/react-query'
import type { ExtensionKind } from './extensions'
import { client, unwrap } from './transport'

/** What trying an item here gave. An item without one was not tried here. */
export interface Tried {
  /** `earlier_version`: tried, but its content changed since. */
  state: 'passed' | 'failed' | 'could_not_run' | 'earlier_version'
  at: string
  took_ms: number
  /** The operating system and processor it ran on. */
  system: string
  /** Why there is no answer, for `could_not_run`. */
  reason?: NotRun | null
}

export type NotRun =
  | { why: 'no_program'; program: string }
  | { why: 'timed_out'; seconds: number }
  | { why: 'not_started'; error: string }
  | { why: 'stopped' }

export interface Trial {
  input: TrialFile
  good: TrialFile
  /** The program and each of its arguments, exactly as they run. */
  command: string[]
  seconds: number
  limits: string[]
}

export interface TrialFile { path: string; text: string }

export interface ItemTrial {
  /** Names the content shown here: a run sends it back, so what runs is what was shown. */
  digest: string
  trial?: Trial | null
  /** Why the trial the item carries cannot be used. */
  problem?: string | null
  running: boolean
  tried?: Tried | null
  /** The end of what the check printed; none beside a result means it was not kept. */
  output?: string | null
}

type Item = { params: { path: { kind: ExtensionKind; id: string } } }
type Answer = Promise<{ data?: ItemTrial; error?: unknown; response: Response }>

// Until the document names the routes, their answers are typed here.
const PATH = '/api/aylul/extensions/{kind}/{id}/trial'
const get = client.GET as unknown as (path: typeof PATH, item: Item) => Answer
const post = client.POST as unknown as (path: typeof PATH, item: Item & { body: { command_id: string; digest: string } }) => Answer

/** Read again while the check runs: another window may have started it. */
export function itemTrialQuery(kind: ExtensionKind, id: string) {
  return queryOptions({
    queryKey: ['item-trial', kind, id], retry: false,
    queryFn: () => unwrap(get(PATH, { params: { path: { kind, id } } })),
    refetchInterval: query => query.state.data?.running === true ? 1_500 : false,
  })
}

export function tryItem(kind: ExtensionKind, id: string, digest: string, commandId: string): Promise<ItemTrial> {
  return unwrap(post(PATH, { params: { path: { kind, id } }, body: { command_id: commandId, digest } }))
}
