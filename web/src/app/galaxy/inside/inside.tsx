// One job: the 2D form of the project: the whole of it, one part, or one thing in a part.
import { tr } from '@/i18n'
import { useQueries, useQuery } from '@tanstack/react-query'
import { useMemo, useState } from 'react'
import { partQuery, standardsQuery, type PartContent } from '@/api/design'
import { elementsQuery, projectStateQuery } from '@/api/project-state'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../../error-line'
import { CORE_ID, matches, type Filter, type Model } from '../model'
import { Canvas } from './canvas'
import { Detail } from './detail'
import { placePart, placeRoot } from './place'
import { DrawnContext, type Drawn } from './drawn'
import { partScope, rootScope, type Facts } from './scope'

export function Inside({ projectId, model, scope, width, selected, filter, onSelect, onOpen }: {
  projectId: string
  model: Model
  /** The node drawn from inside. */
  scope: string
  /** The room a drawing may take, so its cards are laid out for this screen. */
  width: number
  selected: string | null
  filter: Filter
  onSelect: (id: string) => void
  onOpen: (id: string) => void
}) {
  const node = model.byId.get(scope) ?? model.core
  const parts = model.nodes.filter(n => n.kind === 'part' && n.ref.part_id).slice(0, 60)
  const details = useQueries({
    queries: parts.map(part => partQuery(projectId, part.ref.part_id!)),
    combine: results => ({
      contents: new Map(results.flatMap(r => (r.data ? [[r.data.part.id, r.data.part.content] as [string, PartContent]] : []))),
      pending: results.some(r => r.isPending),
      error: results.find(r => r.error)?.error,
    }),
  })
  const state = useQuery(projectStateQuery(projectId))
  const standards = useQuery(standardsQuery(projectId))
  const elements = useQuery(elementsQuery(projectId))
  const [hovered, hover] = useState<string | null>(null)
  const focus = hovered ?? selected
  const lit = useMemo(() => {
    if (focus === null) return null
    const found = new Set([focus])
    for (const link of model.links) {
      if (link.from === focus) found.add(link.to)
      if (link.to === focus) found.add(link.from)
    }
    return found
  }, [model, focus])

  const facts = useMemo((): Facts => ({
    contents: details.contents, parts: state.data?.parts ?? [], standards: standards.data?.base.parts ?? [], elements: elements.data ?? [],
  }), [details.contents, state.data, standards.data, elements.data])
  const drawing = useMemo(() => {
    if (node.id === CORE_ID) return placeRoot(rootScope(model, facts), width)
    if (node.kind !== 'part') return null
    const content = facts.contents.get(node.ref.part_id ?? '')
    return placePart(node, content?.responsibility ?? '', content?.kind ?? null, partScope(model, node, facts), width)
  }, [model, node, facts, width])

  const drawn: Drawn = {
    // A page lists what is linked by name; only a drawing needs it lit.
    projectId, selected, lit: drawing ? lit : null, focus, hover, select: onSelect, open: onOpen,
    faded: n => n.id !== CORE_ID && !matches(filter, n),
  }
  const error = details.error ?? state.error ?? standards.error ?? elements.error
  if (details.pending || state.isPending || standards.isPending || elements.isPending) {
    return <div className="p-6"><SkeletonContent label={tr('galaxy.drawingTheInside')} layout="graph" /></div>
  }
  return (
    <DrawnContext value={drawn}>
      <div className="flex h-full flex-col">
      {error && <div className="px-3"><ErrorLine error={error} /></div>}
      <div className="min-h-0 flex-1">
        {drawing
          ? <Canvas key={node.id} drawing={drawing} label={tr('galaxy.insideOf', { node: node.title })} />
          : <Detail key={node.id} model={model} node={node} elements={facts.elements} />}
      </div>
      </div>
    </DrawnContext>
  )
}
