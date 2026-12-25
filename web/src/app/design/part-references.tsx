// Select existing part identities for an outcome, traversing bounded branches.
import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { type Part } from '@/api/design'
import { partQuery } from '@/api/design'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { usePartPages } from '@/api/design'
import { SkeletonContent, SkeletonText } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'
interface ChoiceProps { projectId: string; selected: string[]; change: (ids: string[]) => void }
export function PartReferences(props: ChoiceProps) {
  const t = useMessages(designMessages)
  return <section className="space-y-2" aria-label={t('referencedParts')}><h4 className="text-sm">{t('referencedParts')}</h4>
    <div className="flex flex-wrap gap-2">{props.selected.map(id => <PartReference key={id} projectId={props.projectId} id={id} />)}</div>
    <PartChoices {...props} />
  </section>
}
function PartReference({ projectId, id }: { projectId: string; id: string }) {
  const t = useMessages(designMessages)
  const part = useQuery(partQuery(projectId, id))
  return <div className="text-sm">{part.data && <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'map', part: id }} dir="auto">{part.data.part.content.title}</Link>}
    {part.isPending && <SkeletonText label={t('loadingPart')} />}<ReadLine read={part} /></div>
}
function PartChoices({ parent, ...props }: ChoiceProps & { parent?: string }) {
  const t = useMessages(designMessages)
  const branch = usePartPages(props.projectId, parent)
  return <div className="space-y-1">{branch.pending && <SkeletonContent label={t('loadingParts')} />}
    {branch.items.map(part => <PartChoice key={part.id} part={part} {...props} />)}
    {branch.next && <Button size="sm" variant="secondary" disabled={branch.loading} onClick={() => void branch.more()}>{t('morePartsButton')}</Button>}
    {branch.error && <ErrorLine error={branch.error} onRetry={branch.again} />}
  </div>
}
function PartChoice({ part, ...props }: ChoiceProps & { part: Part }) {
  const t = useMessages(designMessages)
  const [expanded, setExpanded] = useState(false)
  return <div><div className="flex gap-2 text-sm"><button type="button" aria-label={t(expanded ? 'collapseReference' : 'expandReference', { title: part.content.title })} onClick={() => setExpanded(!expanded)}>{expanded ? '−' : '+'}</button>
    <label><input type="checkbox" checked={props.selected.includes(part.id)} onChange={e => props.change(e.target.checked ? [...props.selected, part.id].sort() : props.selected.filter(id => id !== part.id))} /> {part.content.title}</label>
  </div>{expanded && <div className="ms-4 border-s ps-2"><PartChoices parent={part.id} {...props} /></div>}</div>
}
