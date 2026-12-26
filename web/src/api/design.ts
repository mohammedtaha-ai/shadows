// The project design workspace's server state, from HTTP call to cache.
import { queryOptions, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { writeSaved } from './saved-answer'
import type { components } from './schema'
import { client, unwrap } from './transport'

export type VisionContent = components['schemas']['VisionContent']
export type VisionView = components['schemas']['VisionView']
export type VisionItem = components['schemas']['VisionItem']
export type VisionField = components['schemas']['VisionField']
export type VisionProposal = components['schemas']['VisionProposal']
export type DecisionRecord = components['schemas']['DecisionRecord']
export type Waiting = components['schemas']['ProjectWaiting']
/** Work that stands still until the person acts on its page: a question, a structure, a plan, a merge or a stopped task. */
export type WaitingWork = components['schemas']['WaitingWork']
export type WaitingItem = components['schemas']['WaitingItem']
/** What a card shows: an exception to the structure waits too, and is answered on its own. */
export type WaitingProposal = Exclude<WaitingItem, { kind: 'exception' }>
export type AnsweredItem = components['schemas']['AnsweredItem']
export type MapProposal = components['schemas']['MapProposal']
export type RoadmapProposal = components['schemas']['RoadmapProposal']
export type Analysis = components['schemas']['Analysis']
export type AreaReadiness = components['schemas']['AreaReadiness']
export type ApprovalItem = components['schemas']['ApprovalItem']
export type ApprovalOutcome = components['schemas']['ApprovalOutcome']
export type Identity = components['schemas']['Identity']
export type IdentityView = components['schemas']['IdentityView']
export type AnalysisElement = Analysis['elements'][number]
type DesignChange = components['schemas']['DesignChange']
export type DesignEdit = components['schemas']['DesignEdit']
export type Part = components['schemas']['Part']
export type PartContent = components['schemas']['PartContent']
export type PartView = components['schemas']['PartView']
type PartPage = components['schemas']['PartPage']
export type Outcome = components['schemas']['Outcome']
export type OutcomeContent = components['schemas']['OutcomeContent']
export type OutcomeView = components['schemas']['OutcomeView']
type OutcomePage = components['schemas']['OutcomePage']
export function getOutcome(projectId: string, outcomeId: string): Promise<OutcomeView> {
  return unwrap(client.GET('/api/projects/{id}/design/outcomes/{outcome}', { params: { path: { id: projectId, outcome: outcomeId } } }))
}
export function getOutcomes(projectId: string, parent?: string, after?: string): Promise<OutcomePage> {
  return unwrap(client.GET('/api/projects/{id}/design/outcomes', { params: { path: { id: projectId }, query: { parent, after } } }))
}

export function getPart(projectId: string, partId: string): Promise<PartView> {
  return unwrap(client.GET('/api/projects/{id}/design/parts/{part}', { params: { path: { id: projectId, part: partId } } }))
}
export function getParts(projectId: string, parent?: string, after?: string): Promise<PartPage> {
  return unwrap(client.GET('/api/projects/{id}/design/parts', { params: { path: { id: projectId }, query: { parent, after } } }))
}

export function getVision(projectId: string): Promise<VisionView> {
  return unwrap(client.GET('/api/projects/{id}/design/vision', { params: { path: { id: projectId } } }))
}

export function editDesign(projectId: string, body: DesignEdit): Promise<DesignChange> {
  return unwrap(client.POST('/api/projects/{id}/design/edits', { params: { path: { id: projectId } }, body }))
}

function listVisionProposals(projectId: string): Promise<VisionProposal[]> {
  return unwrap(client.GET('/api/projects/{id}/vision-proposals', { params: { path: { id: projectId } } }))
}

function listMapProposals(projectId: string): Promise<MapProposal[]> {
  return unwrap(client.GET('/api/projects/{id}/map-proposals', {params:{path:{id:projectId}}}))
}
export function approveMapProposal(projectId: string, proposalId: string, commandId: string): Promise<DesignChange> {
  return unwrap(client.POST('/api/projects/{id}/map-proposals/{proposal_id}/approve', {
    params:{path:{id:projectId,proposal_id:proposalId}},body:{command_id:commandId},
  }))
}

function listRoadmapProposals(projectId: string): Promise<RoadmapProposal[]> {
  return unwrap(client.GET('/api/projects/{id}/roadmap-proposals', {params:{path:{id:projectId}}}))
}
export function approveRoadmapProposal(projectId: string, proposalId: string, commandId: string): Promise<DesignChange> {
  return unwrap(client.POST('/api/projects/{id}/roadmap-proposals/{proposal_id}/approve', {
    params:{path:{id:projectId,proposal_id:proposalId}},body:{command_id:commandId},
  }))
}

export function approveVisionProposal(projectId: string, proposalId: string, commandId: string): Promise<DesignChange> {
  return unwrap(client.POST('/api/projects/{id}/vision-proposals/{proposal_id}/approve', {
    params: { path: { id: projectId, proposal_id: proposalId } }, body: { command_id: commandId },
  }))
}

function listDecisions(projectId: string): Promise<DecisionRecord[]> {
  return unwrap(client.GET('/api/projects/{id}/decisions', { params: { path: { id: projectId } } }))
}
export function acceptDecision(projectId: string, decisionId: string, version: number, commandId: string): Promise<DecisionRecord> {
  return unwrap(client.POST('/api/projects/{id}/decisions/{decision}/accept', {
    params: { path: { id: projectId, decision: decisionId } }, body: { command_id: commandId, version },
  }))
}

export function getWaiting(projectId: string): Promise<Waiting> {
  return unwrap(client.GET('/api/projects/{id}/waiting', { params: { path: { id: projectId } } }))
}

export function declineVisionProposal(projectId: string, proposalId: string, commandId: string) {
  return unwrap(client.POST('/api/projects/{id}/vision-proposals/{proposal_id}/decline', {
    params: { path: { id: projectId, proposal_id: proposalId } }, body: { command_id: commandId },
  }))
}

export function declineMapProposal(projectId: string, proposalId: string, commandId: string) {
  return unwrap(client.POST('/api/projects/{id}/map-proposals/{proposal_id}/decline', {
    params: { path: { id: projectId, proposal_id: proposalId } }, body: { command_id: commandId },
  }))
}

export function declineRoadmapProposal(projectId: string, proposalId: string, commandId: string) {
  return unwrap(client.POST('/api/projects/{id}/roadmap-proposals/{proposal_id}/decline', {
    params: { path: { id: projectId, proposal_id: proposalId } }, body: { command_id: commandId },
  }))
}

export function declineDecision(projectId: string, decisionId: string, version: number, commandId: string) {
  return unwrap(client.POST('/api/projects/{id}/decisions/{decision}/decline', {
    params: { path: { id: projectId, decision: decisionId } }, body: { command_id: commandId, version },
  }))
}

function getAnalysis(projectId: string): Promise<Analysis> {
  return unwrap(client.GET('/api/projects/{id}/analysis', { params: { path: { id: projectId } } }))
}

/** Approves every item of the list; each is answered on its own, so one refusal stops no other. */
export async function approveMany(projectId: string, items: ApprovalItem[], commandId: string): Promise<ApprovalOutcome[]> {
  const { results } = await unwrap(client.POST('/api/projects/{id}/approvals', {
    params: { path: { id: projectId } }, body: { command_id: commandId, items },
  }))
  return results
}

export const designKeys = {
  all: (projectId: string) => ['projects', projectId, 'design'],
  analysis: (projectId: string) => ['projects', projectId, 'design', 'analysis'],
  standards: (projectId: string) => ['projects', projectId, 'design', 'standards'],
  stage: (projectId: string) => ['projects', projectId, 'design', 'stage'],
  vision: (projectId: string) => ['projects', projectId, 'design', 'vision'],
  visionProposals: (projectId: string) => ['projects', projectId, 'design', 'vision-proposals'],
  decisions: (projectId: string) => ['projects', projectId, 'design', 'decisions'],
  waiting: (projectId: string) => ['projects', projectId, 'design', 'waiting'],
  mapProposals: (projectId: string) => ['projects', projectId, 'design', 'map-proposals'],
  roadmapProposals: (projectId: string) => ['projects', projectId, 'design', 'roadmap-proposals'],
  part: (projectId: string, partId: string) => ['projects', projectId, 'design', 'part', partId],
  outcome: (projectId: string, outcomeId: string) => ['projects', projectId, 'design', 'outcome', outcomeId],
  collection: (projectId: string, kind: 'parts' | 'outcomes') => ['projects', projectId, 'design', kind],
  page: (projectId: string, kind: 'parts' | 'outcomes', parent?: string, after?: string) => ['projects', projectId, 'design', kind, parent ?? null, after ?? null],
}

export function analysisQuery(projectId: string) {
  return queryOptions({ queryKey: designKeys.analysis(projectId), queryFn: () => getAnalysis(projectId) })
}

/** How many things wait; a daemon from before `work` answers only proposals. */
export function waitingCount(waiting: Waiting | undefined): number {
  return waiting === undefined ? 0 : waiting.items.length + (waiting.work as WaitingWork[] | undefined ?? []).length
}

/** What waits, in whichever project: for an answer given where only its conversation is known. */
export function invalidateAllWaiting(client: QueryClient): void {
  void client.invalidateQueries({ predicate: ({ queryKey: key }) => key[0] === 'projects' && key[2] === 'design' && key[3] === 'waiting' })
}

export function waitingQuery(projectId: string) {
  return queryOptions({ queryKey: designKeys.waiting(projectId), queryFn: () => getWaiting(projectId) })
}

export function standardsQuery(projectId: string) {
  return queryOptions({ queryKey: designKeys.standards(projectId), queryFn: () => getStandards(projectId) })
}

export function stageQuery(projectId: string) {
  return queryOptions({ queryKey: designKeys.stage(projectId), queryFn: () => getStage(projectId) })
}

export function visionQuery(projectId: string) {
  return queryOptions({
    queryKey: designKeys.vision(projectId),
    queryFn: () => getVision(projectId),
  })
}

export function visionProposalsQuery(projectId: string) {
  return queryOptions({ queryKey: designKeys.visionProposals(projectId),
    queryFn: () => listVisionProposals(projectId) })
}

export function decisionsQuery(projectId: string) {
  return queryOptions({ queryKey: designKeys.decisions(projectId), queryFn: () => listDecisions(projectId) })
}

export function mapProposalsQuery(projectId: string) {
  return queryOptions({queryKey:designKeys.mapProposals(projectId),
    queryFn:() => listMapProposals(projectId)})
}

export function roadmapProposalsQuery(projectId: string) {
  return queryOptions({queryKey:designKeys.roadmapProposals(projectId),
    queryFn:() => listRoadmapProposals(projectId)})
}

export function partQuery(projectId: string, partId: string) {
  return queryOptions({ queryKey: designKeys.part(projectId, partId), queryFn: () => getPart(projectId, partId) })
}

export function outcomeQuery(projectId: string, outcomeId: string) {
  return queryOptions({ queryKey: designKeys.outcome(projectId, outcomeId), queryFn: () => getOutcome(projectId, outcomeId) })
}

export function outcomesQuery(projectId: string, parent?: string, after?: string) {
  return queryOptions({ queryKey: designKeys.page(projectId, 'outcomes', parent, after), queryFn: () => getOutcomes(projectId, parent, after) })
}

export function partsQuery(projectId: string, parent?: string, after?: string) {
  return queryOptions({ queryKey: designKeys.page(projectId, 'parts', parent, after), queryFn: () => getParts(projectId, parent, after) })
}
export function designPageQuery<T>(baseKey: readonly unknown[], load: (after?: string) => Promise<T>, after?: string) {
  return queryOptions({ queryKey: [...baseKey, after ?? null], queryFn: () => load(after) })
}
export function saveStandardsAnswer(client: QueryClient, projectId: string, saved: EffectiveStandards, version: NonNullable<EffectiveStandards['additions']>) {
  // A journal refresh can already hold a newer saved version.
  return writeSaved<EffectiveStandards>(client, designKeys.standards(projectId), current =>
    (current?.additions?.number ?? 0) > version.number ? current : { ...(current ?? saved), additions: version })
}

// Accumulate hierarchy pages only while their workspace revisions agree.
interface Page<T> { revision: number; items: T[]; next?: string | null }
export function useDesignPages<T>(baseKey: readonly unknown[], load: (after?: string) => Promise<Page<T>>) {
  const client = useQueryClient()
  const queryKey = designPageQuery(baseKey, load).queryKey
  const first = useQuery(designPageQuery(baseKey, load))
  const [extra, setExtra] = useState<{ revision: number; pages: Page<T>[] } | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<Error | null>(null)
  const pages = first.data === undefined ? [] : [first.data, ...(extra?.revision === first.data.revision ? extra.pages : [])]
  const next = pages.at(-1)?.next
  const more = async () => {
    if (!next || !first.data) return
    setLoading(true); setError(null)
    try {
      const page = await client.fetchQuery({ ...designPageQuery(baseKey, load, next), staleTime: 0 })
      if (page.revision !== first.data.revision) {
        setExtra(null); await client.invalidateQueries({ queryKey })
      } else setExtra({ revision: page.revision, pages: [...(extra?.revision === page.revision ? extra.pages : []), page] })
    } catch (e) { setError(e instanceof Error ? e : new Error(String(e))); void client.invalidateQueries({ queryKey }) }
    finally { setLoading(false) }
  }
  return { items: pages.flatMap(page => page.items), next, more, loading, pending: first.isPending, error: first.error ?? error }
}

export function usePartPages(projectId: string, parent?: string) {
  return useDesignPages(partsQuery(projectId, parent).queryKey.slice(0, -1), after => getParts(projectId, parent, after))
}

export function invalidateDesign(client: QueryClient, projectId: string): void {
  void client.invalidateQueries({ queryKey: designKeys.all(projectId) })
}

export type EffectiveStandards = components['schemas']['EffectiveStandards']

export type StandardsAdditions = components['schemas']['StandardsAdditions']

type StandardsAdditionsVersion = components['schemas']['StandardsAdditionsVersion']

type StageView = components['schemas']['StageView']

/** Compiled-in standards with this project's latest additions. */
function getStandards(projectId: string): Promise<EffectiveStandards> {
  return unwrap(client.GET('/api/projects/{id}/standards', { params: { path: { id: projectId } } }))
}

/** Saves project additions as a new version; retries carry the caller's command id. */
export function saveStandardsAdditions(projectId: string, commandId: string,
  content: StandardsAdditions): Promise<StandardsAdditionsVersion> {
  return unwrap(client.PUT('/api/projects/{id}/standards/additions', {
    params: { path: { id: projectId } }, body: { command_id: commandId, content },
  }))
}

/** The stage computed by the design service. */
function getStage(projectId: string): Promise<StageView> {
  return unwrap(client.GET('/api/projects/{id}/stage', { params: { path: { id: projectId } } }))
}
