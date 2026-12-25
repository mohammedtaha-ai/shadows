// One job: the route table of a daemon holding one project (`p1`) with one
// conversation (`t1`), a ready code index and no code link, and no plan
// (`w1`), instructions or grant unless a test gives it one, for `startApp`.
// Each answer is the contract fixture unless the test overrides it. Test-only.

import type { EffectiveStandards, StandardsAdditions } from '@/api/design'
import type { Plan, PlanListing } from '@/api/workflows'
import type { InstructionsVersion, Project } from '@/api/projects'
import type { Operation, ThreadEntry } from '@/api/threads'
import type { Person, PersonPatch } from '@/api/person'
import type { Answer } from '@/test/test-app'
import type { ProviderInput } from '@/api/aylul-profiles'
import type { EnvironmentView } from '@/api/environment'
import type { HarnessInfo, SignIn } from '@/api/harnesses'
import type { ProjectTurns } from '@/api/usage'
import {
  agentEntry,
  attemptChecksFixture,
  claudeHarness,
  choice,
  codexHarness,
  conversationRolesFixture,
  fakeChoices,
  planFixture,
  planUsageFixture,
  planVersionsFixture,
  projectFixture,
  taskProgress,
  threadFixture,
  userEntry,
} from './contract-fixtures'

async function saveFakeProvider(request: Request): Promise<Response> {
  const input = await request.json() as ProviderInput
  const refuse = (field: string, message: string) => Response.json({ code: 'PROFILE_INVALID', field, message }, { status: 400 })
  const label = input.label?.trim() ?? ''
  if ([...label].length > 64) return refuse('label', 'Label must be at most 64 characters.')
  if (/\p{Cc}/u.test(label)) return refuse('label', 'Label must not contain control characters.')
  if (!input.preset) {
    const url = input.base_url?.trim() ?? ''
    const match = /^(https?):\/\/([^/?#]*)/.exec(url)
    const host = match?.[2]?.split(':')[0]
    if (!match || !host || /[@%\\\s]/u.test(url) || (match[1] === 'http' && host !== 'localhost' && host !== '127.0.0.1')) return refuse('base_url', 'Base URL must use HTTPS or loopback HTTP, with a host, no credentials, and no invalid authority or whitespace.')
    const name = input.name?.trim() ?? ''
    if (!name || new TextEncoder().encode(name).length > 256) return refuse('name', 'Name must be 1 to 256 bytes.')
  }
  if (input.models.length < 1 || input.models.length > 20) return refuse('models', 'Models must be 1 to 20 ids.')
  const seen = new Set<string>()
  for (const [index, model] of input.models.entries()) {
    const field = `models[${index}].id`
    if (model.id === 'default') return refuse(field, 'default is reserved.')
    if ([...model.id].length < 1 || [...model.id].length > 128 || /[\s\p{Cc}\uFEFF]/u.test(model.id)) return refuse(field, 'Model ids must be 1 to 128 printable characters with no spaces.')
    if (seen.has(model.id)) return refuse(field, 'Each model is listed once.')
    seen.add(model.id)
    if (model.context_window != null && (model.context_window < 1000 || model.context_window > 10000000)) return refuse(`models[${index}].context_window`, 'Context window must be from 1000 to 10000000.')
  }
  return Response.json({ slug: 'fixture-provider', name: input.name ?? input.preset, preset: input.preset, label: input.label, base_url: input.base_url ?? 'https://example.com', models: input.models.map(model => ({ ...model, context_window: model.context_window ?? 200000 })), key_set: false, created_at: 'now', updated_at: 'now' })
}

/** A usage report's part about the projects when none of them ran a turn. */
export const noProjectTurns: ProjectTurns = {
  since: '2026-10-01T08:00:00.000Z',
  total: { turns: 0, unreported: 0, on_subscription: 0, tokens_in: 0, tokens_out: 0 },
  by_project: [], by_agent: [], by_session: [],
}

/** A program that holds a sign-in, with no turn yet that shows whether it works. */
const signedInBefore: { account: null; sign_in: SignIn } = {
  account: null, sign_in: { state: 'unknown', stored: true, how: null, worked_at: null, refused_at: null },
}

/** A project that saved nothing of what it needs to run. */
export const noEnvironment: EnvironmentView = {
  revision: 0, source: 'empty', platform: 'windows', secrets_available: true, secrets: [], missing_secrets: [], unreadable_secrets: [], kept_from_agents: [], runs: [],
  content: { commands: [], dev_url: null, secret_names: [], variables: [], setup: { linux: null, macos: null, windows: null } },
}

/** Codex as Core lists it when configured: `read-only` is its only mode. */
export const codexConfigured: HarnessInfo = { ...codexHarness, available: true, reason: null }

interface Overrides {
  /** `GET /api/harnesses`; Claude Code and an unconfigured Codex by default. */
  harnesses?: HarnessInfo[]
  usage?: Answer
  person?: Answer
  project?: Project
  entries?: ThreadEntry[]
  operations?: Operation[]
  /** `POST /api/threads/t1/session` */
  session?: Answer
  /** `PUT /api/threads/t1/session/model`; by default the session takes the
   * model and answers `fakeChoices` holding it. */
  model?: Answer
  /** `PUT /api/threads/t1/session/effort`; by default the session takes the
   * effort and answers `fakeChoices` holding it. */
  effort?: Answer
  /** `POST /api/threads/t1/turns` */
  start?: Answer
  /** `POST /api/threads/t1/fork` */
  fork?: Answer
  /** `GET /api/projects/p1/workflows`; none by default. */
  plans?: PlanListing[]
  /** `GET /api/workflows/w1`; `planFixture()` by default. */
  plan?: Answer
  /** `GET /api/workflows/w1/versions/1/progress`; every task of the plan, not done and not started, by default. */
  progress?: Answer
  /** `GET /api/workflows/w1/versions/1/usage`; empty by default. */
  planUsage?: Answer
  /** `POST /api/workflows/w1/approve` */
  approve?: Answer
  /** `GET /api/workflows/w1/versions/1/tasks/1`; an unstarted task Start may run. */
  taskRun?: Answer
  /** `GET .../tasks/1/attempts`; none by default. */
  attempts?: Answer
  /** `POST .../tasks/1/attempts` */
  startAttempt?: Answer
  /** `POST /api/attempts/a1/stop` */
  stopAttempt?: Answer
  /** `PUT .../tasks/1/done` */
  markDone?: Answer
  /** `GET /api/attempts/a1/diff`; none by default. */
  attemptDiff?: Answer
  /** The project's saved instructions; none by default. */
  instructions?: InstructionsVersion

}

export function answers(o: Overrides = {}): Record<string, Answer> {
  // Kept as the daemon keeps it: a refetch after a PATCH reads what the PATCH
  // saved, as it does against the real daemon.
  let project = o.project ?? projectFixture
  let person: Person = typeof o.person === 'object' && o.person !== null
    ? o.person as Person
    : { name: null, aylul_calls_me: null, language: null, theme: 'system', updated_at: null }
  let instructions = o.instructions ?? null
  let standards: EffectiveStandards = {
    structure: { id: 'full', name: 'Full' },
    base: { version: 3,
      parts: [
        { name: 'backend', owns: 'All logic.', presence: 'required', layers: [
          { id: 'domain', role: 'Business rules', required: true, may_use: [] },
          { id: 'application', role: 'Use cases', required: true, may_use: [{ part_kind: null, layer: 'domain' }] },
        ] },
        { name: 'database', owns: 'Schema and storage.', presence: 'required', layers: [] },
        { name: 'api', owns: 'Versioned API.', presence: 'waivable', layers: [] },
        { name: 'frontend', owns: 'The interface only.', presence: 'waivable', layers: [] },
        { name: 'integration', owns: 'Outside services.', presence: 'optional', layers: [] },
      ],
      rules: [
        { id: 'S1', text: 'Each service owns its tables.', parts: ['backend', 'database'] },
        { id: 'S10', text: 'Each runnable part has one owner object. Services use declared dependencies.', parts: [] },
      ],
    }, additions: null,
  }
  return {
    'GET /api/aylul/agent-template': { instructions: 'Synthetic bundled agent instructions.' },
    'GET /api/aylul/extensions': { plugins: [], skills: [], mcp: [] },
    ...Object.fromEntries(['work', 'aylul', 'agent-a'].map(slug => [`GET /api/aylul/agents/${slug}/extensions`, { plugins: [], skills: [], mcp: [] }])),
    'GET /api/aylul/usage': o.usage ?? { by_provider: [], by_model: [], project_turns: noProjectTurns },
    // The AYLUL sidebar lists groups on every AYLUL page.
    'GET /api/groups': [],
    'GET /api/me': typeof o.person === 'function' ? o.person : () => Response.json(person),
    'PATCH /api/me': async (request: Request) => {
      const { command_id: _command, ...input } = await request.json() as PersonPatch & { command_id: string }
      if (input.theme === null) {
        return Response.json({ code: 'INVALID_COMMAND', message: 'the request body is not valid JSON for this route' }, { status: 400 })
      }
      if (Object.keys(input).length === 0) {
        return Response.json({ code: 'PROFILE_INVALID', message: 'invalid profile: person patch has no fields' }, { status: 400 })
      }
      person = { ...person, ...input, updated_at: '2026-10-21T00:00:00Z' }
      return Response.json(person)
    },
    'GET /api/aylul/provider-presets': [
  { id: 'minimax', name: 'MiniMax', region: 'international', base_url: 'https://api.minimax.io/anthropic' },
  { id: 'minimax-china', name: 'MiniMax', region: 'china', base_url: 'https://api.minimaxi.com/anthropic' },
  { id: 'anthropic', name: 'Anthropic', region: null, base_url: 'https://api.anthropic.com' },
  { id: 'deepseek', name: 'DeepSeek', region: null, base_url: 'https://api.deepseek.com/anthropic' },
  { id: 'openrouter', name: 'OpenRouter', region: null, base_url: 'https://openrouter.ai/api' },
  { id: 'moonshot', name: 'Moonshot (Kimi)', region: 'international', base_url: 'https://api.moonshot.ai/anthropic' },
  { id: 'moonshot-china', name: 'Moonshot (Kimi)', region: 'china', base_url: 'https://api.moonshot.cn/anthropic' },
],
    'POST /api/aylul/providers/test': { ok: true, listed: false, models: [] },
    'POST /api/aylul/providers': saveFakeProvider,
    'PUT /api/aylul/providers/fixture-provider': saveFakeProvider,
    'PUT /api/aylul/providers/p': saveFakeProvider,
    'POST /api/aylul/providers/fixture-provider/test': { ok: true, listed: false, models: [] },
    'GET /api/harnesses': o.harnesses ?? [claudeHarness, codexHarness],
    'GET /api/harnesses/claude-code/catalog': {
      harness: 'claude-code',
      models: [
        { id: 'fake-large', label: 'Fake large', description: null, efforts: [choice('low'), choice('high')] },
        { id: 'fake-small', label: 'Fake small', description: null, efforts: [choice('low')] },
        { id: 'fake-tiny', label: 'Fake tiny', description: null, efforts: [] },
      ],
    },
    'GET /api/harnesses/claude-code/account': signedInBefore,
    'GET /api/harnesses/codex/account': signedInBefore,
    'GET /api/harnesses/permissions': { permissions: [], unread: [] },
    'GET /api/projects/p1/repository-settings': { digest: null, accepted: false, refused: false, files: [], git: { digest: null, accepted: false, refused: false, files: [] } },
    'GET /api/projects/p1/environment': noEnvironment,
    'GET /api/projects': () => Response.json([project]),
    'GET /api/projects/p1/threads': [threadFixture],
    'GET /api/projects/p1/conversation-roles': conversationRolesFixture,
    'GET /api/threads/t1/anchor': { anchor: null },
    'GET /api/projects/p1/agreements': [],
    'GET /api/projects/p1/standards': () => Response.json(standards),
    'GET /api/projects/p1/stage': () => Response.json({
      stage: 'idea', missing: [], drift: [], map_revision: 1,
    }),
    'PUT /api/projects/p1/standards/additions': async (request: Request) => {
      const { content } = await request.json() as { content: StandardsAdditions }
      const additions = { number: (standards.additions?.number ?? 0) + 1, content, created_at: '2026-10-10T00:00:00Z' }
      standards = { ...standards, additions }
      return Response.json(additions)
    },
    'GET /api/threads/t1': threadFixture,
    'GET /api/threads/t1/entries': o.entries ?? [userEntry('u1', 'hi'), agentEntry('a1', 'hello')],
    'GET /api/threads/t1/operations': o.operations ?? [],
    'GET /api/threads/t1/queue': [],
    'POST /api/threads/t1/session': o.session ?? fakeChoices,
    'PUT /api/threads/t1/session/model':
      o.model ??
      (async (r: Request) => {
        const { model } = (await r.json()) as { model: string }
        return Response.json({ ...fakeChoices, current: { ...fakeChoices.current, model } })
      }),
    'PUT /api/threads/t1/session/effort':
      o.effort ??
      (async (r: Request) => {
        const { effort } = (await r.json()) as { effort: string }
        return Response.json({ ...fakeChoices, current: { ...fakeChoices.current, effort } })
      }),
    'POST /api/threads/t1/turns':
      o.start ?? (() => Response.json({ operation_id: 'op1' }, { status: 202 })),
    // The two PATCHes answer what they were asked to become.
    'PATCH /api/threads/t1': async (r: Request) => {
      const { harness } = (await r.json()) as { harness: string }
      return Response.json({ ...threadFixture, harness })
    },
    'PATCH /api/projects/p1': async (r: Request) => {
      const { allowed_modes } = (await r.json()) as { allowed_modes: Record<string, string[]> }
      project = { ...project, allowed_modes }
      return Response.json(project)
    },
    'POST /api/threads/t1/fork':
      o.fork ?? (() => Response.json({ ...threadFixture, id: 't9' }, { status: 201 })),
    'GET /api/projects/p1/workflows': (request: Request) => {
      const url = new URL(request.url)
      const all = o.plans ?? []
      if (url.searchParams.get('archived') === 'true') {
        return Response.json(all)
      }
      return Response.json(all.filter((p) => p.plan_state !== 'Archived'))
    },
    'GET /api/workflows/w1': o.plan ?? planFixture(),
    'GET /api/workflows/w1/versions/1/usage': o.planUsage ?? planUsageFixture(),
    'GET /api/workflows/w1/versions/1/progress': o.progress ?? (() => {
      const basePlan = typeof o.plan === 'function' ? planFixture() : (o.plan ?? planFixture())
      return Response.json((basePlan as Plan).tasks.map((t) => taskProgress(t.number)))
    }),
    'GET /api/plans/plan1': () => {
      const basePlan = typeof o.plan === 'function' ? planFixture() : (o.plan ?? planFixture())
      return Response.json(planVersionsFixture(basePlan as Plan))
    },
    'POST /api/plans/plan1/archive': () => {
      const basePlan = typeof o.plan === 'function' ? planFixture() : (o.plan ?? planFixture())
      return Response.json(planVersionsFixture({ ...(basePlan as Plan), plan_state: 'Archived' }))
    },
    'POST /api/plans/plan1/unarchive': () => {
      const basePlan = typeof o.plan === 'function' ? planFixture() : (o.plan ?? planFixture())
      return Response.json(planVersionsFixture({ ...(basePlan as Plan), plan_state: 'Active' }))
    },
    'POST /api/workflows/w1/approve':
      o.approve ??
      (() =>
        Response.json({
          workflow_id: 'w1',
          version: 1,
          revision: 3,
          frozen_at: '2026-09-25T00:00:00Z',
        })),
    'GET /api/workflows/w1/versions/1/tasks/1': o.taskRun ?? {
      task: 1, author_waiting: false, done: false, done_at: null, done_reason: null, latest: null, needs: [],
      start: { allowed: true, code: null, reason: null, clash: [] },
      executor: { harness: 'claude-code', model: 'fake-large', effort: 'high', chosen_at: 'now', chosen_by: 'planner' },
      confirmation: null,
    },
    'GET /api/workflows/w1/versions/1/tasks/1/care': { tier: 'ordinary', raised_from: null, reasons: [] },
    'GET /api/workflows/w1/versions/1/tasks/1/attempts': o.attempts ?? [],
    'POST /api/workflows/w1/versions/1/tasks/1/attempts': o.startAttempt ??
      (() => Response.json({ code: 'task_busy', reason: 'Another attempt is running.' }, { status: 409 })),
    'POST /api/attempts/a1/stop': o.stopAttempt ??
      (() => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'the session could not be terminated' }, { status: 500 })),
    'PUT /api/workflows/w1/versions/1/tasks/1/done': o.markDone ??
      (() => Response.json({ code: 'command_conflict', reason: 'the command id was used for another request' }, { status: 409 })),
    'GET /api/attempts/a1/diff': o.attemptDiff ?? [],
    'GET /api/attempts/a1/changes': { writes: [], declared: [], files: [], source: 'none', more: 0 },
    'GET /api/attempts/a1/checks': attemptChecksFixture(),
    'GET /api/attempts/a2/checks': attemptChecksFixture(),
    'GET /api/projects/p1/planner-instructions': () => Response.json(instructions),
    'PUT /api/projects/p1/planner-instructions': async (r: Request) => {
      const { body } = (await r.json()) as { body: string }
      const number = (instructions?.number ?? 0) + 1
      instructions = { body, number, created_at: '2026-09-25T09:30:00Z' }
      return Response.json(instructions)
    },
    'GET /api/projects/p1/design/vision': { revision: 0, content: {
      purpose: [], users: [], goals: [], boundaries: [], technical_direction: [],
    } },
    'GET /api/projects/p1/vision-proposals': [],
    'GET /api/projects/p1/waiting': { items: [], answered: [] },
    'GET /api/projects/p1/executions': [],
    'GET /api/projects/p1/map-proposals': [],
    'GET /api/projects/p1/roadmap-proposals': [],
    'GET /api/external-connections': [],
    'GET /api/projects/p1/planner-extensions': { skills: [], mcp: [], plugins: [] },
    'GET /api/projects/p1/code/links': [],
    'GET /api/projects/p1/code/servers': [],
  }
}

/** A page of `rows` as the daemon cuts it: ascending, at most `limit` (200 by default), by
 * `before`, `after` or `around` an ordinal, the newest when none is given. A fixture's array order
 * is its order of ordinals. */
export function entryPageOf(rows: readonly ThreadEntry[], params: URLSearchParams) {
  const limit = Number(params.get('limit') ?? 200)
  const before = params.get('before'), after = params.get('after'), around = params.get('around')
  const first = (test: (ordinal: number) => boolean) => {
    const found = rows.findIndex(row => test(row.ordinal))
    return found === -1 ? rows.length : found
  }
  let start = Math.max(0, rows.length - limit)
  let end = rows.length
  if (before !== null) { end = first(ordinal => ordinal >= Number(before)); start = Math.max(0, end - limit) }
  else if (after !== null) { start = first(ordinal => ordinal > Number(after)); end = Math.min(rows.length, start + limit) }
  else if (around !== null) {
    const at = Math.min(first(ordinal => ordinal >= Number(around)), rows.length - 1)
    start = Math.max(0, Math.min(at - Math.floor(limit / 2), rows.length - limit))
    end = Math.min(rows.length, start + limit)
  }
  return {
    items: rows.slice(start, end),
    has_older: start > 0 && end > start,
    has_newer: end < rows.length && end > start,
    head_ordinal: rows.at(-1)?.ordinal ?? null,
  }
}

/** The paged and by-id entry reads, cut from the same thread's whole-array answer when a test
 * gave only that: a thread's page route that a test does give is answered as given. Undefined
 * for any other request. */
export async function entryReadFallback(request: Request, table: Record<string, Answer>): Promise<Response | undefined> {
  if (request.method !== 'GET') return undefined
  const url = new URL(request.url)
  const match = /^\/api\/threads\/([^/]+)\/entries\/([^/]+)$/.exec(url.pathname)
  if (match === null) return undefined
  const whole = table[`GET /api/threads/${match[1]}/entries`]
  if (whole === undefined) return undefined
  const rows = (typeof whole === 'function'
    ? await (await (whole as (r: Request) => Response | Promise<Response>)(request)).json()
    : whole) as ThreadEntry[]
  if (match[2] === 'page') return Response.json(entryPageOf(rows, url.searchParams))
  const found = rows.find(row => row.id === match[2])
  return found === undefined ? new Response('no such entry', { status: 404 }) : Response.json(found)
}
