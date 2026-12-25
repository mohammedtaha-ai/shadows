// One job: what the open project holds for the words being searched: its tasks, decisions, files and code.
import { useQuery, type UseQueryResult } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { CodeXml, FileText, Gavel, ListChecks, type LucideIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { codeSymbolsQuery, useCodeFiles } from '@/api/code'
import { decisionsQuery } from '@/api/design'
import { galaxyQuery, type GalaxyNode } from '@/api/galaxy'
import type { Project } from '@/api/projects'
import { taskLabel } from '@/api/task-label'
import { usePanels } from '@/app/panels'
import { panelsMessages } from '@/app/panels/messages'
import { useMessages } from '@/i18n'
import { fitting, wordsOf } from './matching'
import { paletteMessages } from './messages'

export const MOST = 8
/** A pause in typing this long before Core is asked about the words. */
const PAUSE_MS = 250
/** Core is not asked about fewer letters: they are in almost everything. */
export const LETTERS = 2

export interface FoundRow {
  id: string
  icon: LucideIcon
  label: string
  /** Where the words stand in the label, when it is a stretch of a longer text. */
  marks?: readonly { start: number; length: number }[]
  /** Where it stands, or more of what it says; several parts may each be in a language of their own. */
  under?: string | readonly string[]
  /** The label or what is under it is written in code, so it reads left to right. */
  code?: 'label' | 'under' | 'both'
  /** The project it is of. */
  project: string
  open: () => unknown
}

export type Read = Pick<UseQueryResult<unknown, Error>, 'data' | 'error' | 'dataUpdatedAt' | 'refetch' | 'isFetching'>

export interface Source {
  id: string
  name: string
  read: Read
  /** All it will answer for these words is here. */
  ready: boolean
  find: () => { rows: FoundRow[]; more: boolean }
}

export interface FoundGroup {
  id: string
  name: string
  rows: FoundRow[]
  more: boolean
}

/** Each source's rows as they first came for these words, in the order they came: what arrives later goes
 * below, and what is read again changes nothing, so no row moves under a finger or the keyboard. */
export function useSteady(typed: string, sources: readonly Source[]): FoundGroup[] {
  const [held, setHeld] = useState<{ typed: string; groups: FoundGroup[] }>({ typed: '', groups: [] })
  const kept = held.typed === typed ? held.groups : []
  const come = sources.filter(source => source.ready && !kept.some(group => group.id === source.id))
    .map(({ id, name, find }) => ({ id, name, ...find() }))
  const groups = come.length === 0 ? kept : [...kept, ...come]
  if (held.typed !== typed || come.length > 0) setHeld({ typed, groups })
  // The same list of several projects stands under one name while nothing came between them.
  return groups.filter(group => group.rows.length > 0).reduce<FoundGroup[]>((drawn, group) => {
    const last = drawn.at(-1)
    return last?.name === group.name ? [...drawn.slice(0, -1), { ...last, more: last.more || group.more, rows: [...last.rows, ...group.rows] }] : [...drawn, group]
  }, [])
}

/** Whether nothing more was typed for a moment. */
export function useSettled(value: string): boolean {
  const [settled, setSettled] = useState<string | null>(null)
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), PAUSE_MS)
    return () => clearTimeout(timer)
  }, [value])
  return settled === value
}

/** `typed` is empty while nothing is searched. `notes` are what these sources cannot answer, in the person's words. */
export function useProjectSources(project: Project | undefined, typed: string): { sources: Source[]; notes: string[] } {
  const t = useMessages(paletteMessages)
  const panel = useMessages(panelsMessages)
  const navigate = useNavigate()
  const { openFile } = usePanels()
  const words = wordsOf(typed)
  const projectId = project?.id ?? ''
  const on = project !== undefined && words.length > 0
  const inFolder = on && project.directory != null
  const settled = useSettled(typed) && typed.length >= LETTERS
  const tasks = useQuery({ ...galaxyQuery(projectId), enabled: on })
  const decisions = useQuery({ ...decisionsQuery(projectId), enabled: on })
  const files = useCodeFiles(projectId, inFolder)
  const code = useQuery({ ...codeSymbolsQuery(projectId, typed), enabled: inFolder && settled })
  if (!on) return { sources: [], notes: [] }

  const of = project.name
  const listing = files.data?.pages.at(-1)?.state
  const listed = files.data?.pages.flatMap(page => page.entries).filter(entry => entry.kind === 'file') ?? []
  const sources: Source[] = [
    { id: 'tasks', name: t('tasks'), read: tasks, ready: tasks.data !== undefined, find: () => {
      const { nodes } = tasks.data!
      const plans = new Map(nodes.filter(node => node.kind === 'plan').map(plan => [plan.id, plan.title]))
      const planOf = (task: GalaxyNode) => plans.get(task.parent ?? '')
      const { items, more } = fitting(nodes.filter(node => node.kind === 'task'), words, MOST, task => task.title,
        task => `${task.ref.task == null ? '' : taskLabel(task.ref.task)} ${planOf(task) ?? ''}`)
      return { more, rows: items.flatMap(node => {
        const { workflow_id, version, task } = node.ref
        return workflow_id == null || version == null || task == null ? [] : [{
          id: node.id, icon: ListChecks, label: `${taskLabel(task)} ${node.title}`, under: planOf(node), project: of,
          open: () => navigate({ to: '/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task',
            params: { projectId, workflowId: workflow_id, version: String(version), task: String(task) } }),
        }]
      }) }
    } },
    { id: 'decisions', name: t('decisions'), read: decisions, ready: decisions.data !== undefined, find: () => {
      const { items, more } = fitting(decisions.data!, words, MOST, one => one.title, one => `${one.id} ${one.decision} ${one.rationale}`)
      return { more, rows: items.map(one => ({
        id: `${one.id} ${one.version}`, icon: Gavel, label: one.title, under: one.decision, project: of,
        open: () => navigate({ to: '/projects/$projectId/workspace', params: { projectId }, search: { view: 'decisions' }, hash: `decision-${one.id}-${one.version}` }),
      })) }
    } },
  ]
  if (inFolder) sources.push(
    { id: 'files', name: t('files'), read: files,
      ready: files.data !== undefined && !files.readOn && !files.isFetchingNextPage && listing !== 'indexing', find: () => {
        const { items, more } = fitting(listed, words, MOST, entry => nameOf(entry.path), entry => entry.path)
        return { more, rows: items.map(({ path }) => ({
          id: path, icon: FileText, label: nameOf(path), under: path, code: 'both' as const, project: of, open: () => openFile({ path }),
        })) }
      } })
  if (inFolder && typed.length >= LETTERS) sources.push(
    { id: 'code', name: t('code'), read: code, ready: settled && code.data !== undefined, find: () => {
      // Files have their own group, and a guess holds none of the words that were typed.
      const known = new Set(listed.map(entry => entry.path))
      const hits = code.data!.symbols.filter(one => one.matched !== 'some' && !(one.kind === 'file' && known.has(one.path)))
      return { more: hits.length > MOST || code.data!.more, rows: hits.slice(0, MOST).map(one => ({
        id: `${one.path}:${one.line}:${one.name}`, icon: one.kind === 'file' ? FileText : CodeXml,
        label: one.parent == null ? one.name : `${one.parent}.${one.name}`, under: `${one.path}:${one.line}`, code: 'both' as const, project: of,
        open: () => openFile({ path: one.path, line: one.line }),
      })) }
    } })

  const index = code.data?.index
  const notes = [
    t(inFolder ? 'onlyHere' : 'onlyHereNoFolder', { project: of }),
    ...tasks.data?.truncated === true ? [t('tasksPartial')] : [],
    ...listing === 'missing' || index?.state === 'directory_missing' ? [panel('folderGone')] : [],
    ...files.hasNextPage && !files.readOn && !files.isFetchingNextPage ? [t('filesPartial', { n: listed.length })] : [],
    ...index?.state === 'indexing' ? [t('codeReading', { done: index.done, found: index.found })] : [],
    ...index?.state === 'inactive' ? [t('codeOld')] : [],
  ]
  return { sources, notes }
}

function nameOf(path: string): string {
  return path.slice(path.lastIndexOf('/') + 1)
}
