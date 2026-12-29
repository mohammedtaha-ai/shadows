// One job: a plan's branch, its pull request and what the project does with its plans' work.
import { queryOptions, type QueryClient } from '@tanstack/react-query'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { ApiError, client, unwrap } from './transport'
import { retryLost } from './error'

type Schemas = components['schemas']
export type Branch = Schemas['Branch']
export type BranchAct = Schemas['BranchAct']
export type PlanBranch = Schemas['PlanBranch']
export type PlanChoices = Schemas['PlanChoices']
export type ProjectBranches = Schemas['ProjectBranches']
export type ProjectBranching = Schemas['ProjectBranching']
export type PullRequestRead = Schemas['PullRequestRead']
export type PullCheck = Schemas['PullCheck']
export type PullComment = Schemas['PullComment']
/** Shadows' word to the Planner that a branch tasks waited for is merged. */
export interface BranchNotice {
  kind: 'branch_merged'
  plan_id: string
  workflow_id: string
  plan_title: string
  branch: string
  base: string
  waiting: string[]
}

const branchKeys = {
  all: () => ['branches'] as const,
  plan: (workflowId: string) => ['branches', 'plan', workflowId] as const,
  project: (projectId: string) => ['branches', 'project', projectId] as const,
}

export function planBranchQuery(workflowId: string) {
  return queryOptions({
    queryKey: branchKeys.plan(workflowId),
    queryFn: () => unwrap(client.GET('/api/workflows/{workflow}/branch', { params: { path: { workflow: workflowId } } })),
    retry: retryLost,
  })
}

export function projectBranchesQuery(projectId: string) {
  return queryOptions({
    queryKey: branchKeys.project(projectId),
    queryFn: () => unwrap(client.GET('/api/projects/{id}/branches', { params: { path: { id: projectId } } })),
    retry: retryLost,
  })
}

/** PlanBranchChanged, and a task's progress, move what any branch read says. */
export function invalidateBranches(cache: QueryClient): void {
  void cache.invalidateQueries({ queryKey: branchKeys.all() })
}

export async function actOnBranch(workflowId: string, commandId: string, act: BranchAct, task: number | null): Promise<PlanBranch> {
  try {
    return await unwrap(client.POST('/api/workflows/{workflow}/branch/act', {
      params: { path: { workflow: workflowId } }, body: { command_id: commandId, act, task },
    }))
  } catch (error) { throw withReason(error) }
}

export async function choosePlanBranch(workflowId: string, choices: PlanChoices): Promise<PlanBranch> {
  try {
    return await unwrap(client.PUT('/api/workflows/{workflow}/branch', {
      params: { path: { workflow: workflowId } }, body: choices,
    }))
  } catch (error) { throw withReason(error) }
}

export function setProjectBranching(projectId: string, settings: ProjectBranching): Promise<ProjectBranches> {
  return unwrap(client.PUT('/api/projects/{id}/branches', { params: { path: { id: projectId } }, body: settings }))
}

export function savePlanBranchAnswer(cache: QueryClient, workflowId: string, saved: PlanBranch) {
  return writeSaved(cache, branchKeys.plan(workflowId), saved)
}

export function saveProjectBranchesAnswer(cache: QueryClient, projectId: string, saved: ProjectBranches) {
  return writeSaved(cache, branchKeys.project(projectId), saved)
}

/** A refusal answers `{ code, reason }`; the error then says Core's reason. */
function withReason(error: unknown): unknown {
  if (!(error instanceof ApiError) || error.problem.kind !== 'http') return error
  try {
    const body = JSON.parse(error.problem.body) as { reason?: unknown }
    if (typeof body.reason === 'string') return new ApiError(error.problem, body.reason, { cause: error })
  } catch { /* not a refusal */ }
  return error
}
