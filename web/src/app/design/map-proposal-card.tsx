import type { ReactNode } from 'react'
import { panelVariants } from '@/components/ui/panel'
import { useProposalApproval } from './use-proposal-approval'
import { ProposalApproval } from './proposal-approval'
import type { ThreadEntry } from '@/api/threads'
import {approveMapProposal,declineMapProposal,type MapProposal} from '@/api/design'
import { mapProposalsQuery, partQuery } from '@/api/design'
import { useQuery } from '@tanstack/react-query'
import {MapPartDetails} from './map-part-details'
import { mapHeading, mapName } from './proposal-name'
import { useMessages } from '@/i18n'
import { FollowsStructure } from '../structure'
import { designMessages } from '../design-messages'

function snapshot(entry:ThreadEntry): MapProposal | null {
  const card = entry.card
  if (!card || typeof card.id !== 'string' || !['first','add','change'].includes(String(card.action))
    || !Array.isArray(card.parts) || !Array.isArray(card.waivers)) return null
  if (card.parts.some(p => !p || typeof p !== 'object' || Array.isArray(p)
    || typeof p.key !== 'string' || !p.content || typeof p.content !== 'object'
    || Array.isArray(p.content) || typeof p.content.title !== 'string')) return null
  if (card.waivers.some(w => !w || typeof w !== 'object' || Array.isArray(w)
    || typeof w.part !== 'string' || typeof w.reason !== 'string')) return null
  return card as unknown as MapProposal
}

// A card draws a conversation entry's snapshot, or a live external proposal row (no conversation).
export function MapProposalCard({ entry, proposal, projectId, actions }: {
  entry?:ThreadEntry;proposal?:MapProposal;projectId:string; actions?: ReactNode}) {
  const t = useMessages(designMessages)
  const proposed = proposal ?? (entry ? snapshot(entry) : null)
  const approval = useProposalApproval({
    projectId, proposalId: actions === undefined ? (proposed?.id ?? null) : null,
    proposalsQuery: mapProposalsQuery(projectId), approveProposal: approveMapProposal, declineProposal: declineMapProposal, external: proposal !== undefined,
  })
  if (!proposed) return <p dir="auto">{entry?.body}</p>
  return <article
    data-map-proposal={proposed.id}
    className={panelVariants({ className: 'space-y-4' })}
  >
    <h3 className="font-semibold text-foreground">{mapHeading(proposed.action, t)}</h3>
    {proposed.action === 'first' && <FollowsStructure projectId={projectId} proposal={proposed} />}
    {proposed.old && <section className="rounded-xl border border-accent-line/20 bg-background/70 p-3 text-sm"><h4>{t('changedFields')}</h4>
      {Object.keys(proposed.old).filter(key => JSON.stringify(proposed.old?.[key as keyof typeof proposed.old])
        !== JSON.stringify(proposed.parts[0]?.content[key as keyof typeof proposed.old])).map(key =>
        <p key={key}><strong dir="ltr">{key}</strong>: <del dir="auto">{JSON.stringify(proposed.old?.[key as keyof typeof proposed.old])}</del>
          {' → '}{JSON.stringify(proposed.parts[0]?.content[key as keyof typeof proposed.old])}</p>)}
    </section>}
    {proposed.action==='change' && (proposed.old_parent ?? null)!==(proposed.parts[0]?.parent ?? null)
      && <MoveLine projectId={projectId} parent={proposed.parts[0]?.parent ?? null} />}
    <PartTree parts={proposed.parts} projectId={projectId} first={proposed.action==='first'} />
    {proposed.waivers.length>0 && <section
      aria-label={t('mapWaivers')}
      className="space-y-2 rounded-xl border border-warning/40 bg-warning/10 p-3"
    >
      <h4 className="font-medium text-warning">{t('includesWaivers')}</h4>
      {proposed.waivers.map(w => (
        <p key={w.part} dir="auto">{t('withoutReason', { part: w.part, reason: w.reason })}</p>
      ))}
    </section>}
    {actions ?? <ProposalApproval
      approval={approval}
      threadId={(entry ?? proposed).thread_id ?? null}
      name={mapName(proposed, t)}
      buttonLabel={proposed.waivers.length ? t('approveMapAndWaivers') : t('approveMap')}
      textClass="text-sm"
    />}
  </article>
}

function PartTree({parts,projectId,first,parent=null,depth=0}: {parts:MapProposal['parts'];projectId:string;
  first:boolean;parent?:string | null;depth?:number}) {
  if (depth>parts.length) return null
  return <ul className="space-y-3 border-s border-accent-line/25 ps-3">{parts.filter(p => !first || (p.parent_key ?? null)===parent).map(p =>
    <li key={p.key} id={`map-part-${p.key}`} className="space-y-2">
      <h4 dir="auto" className="font-medium text-foreground">{p.content.title}</h4>
      <p dir="auto" className="whitespace-pre-wrap">{p.content.responsibility}</p>
      <p dir="auto" className="whitespace-pre-wrap text-sm text-muted-foreground">
        {p.content.design}
      </p>
      <MapPartDetails content={p.content} projectId={projectId} groups={first ? parts.filter(child =>
        child.parent_key===p.key && p.content.kind != null
        && child.content.kind?.trim()===p.content.kind.trim()).map(child => ({
          title:child.content.title,anchor:`map-part-${child.key}`,
        })) : []} />
      {first && parts.some(child => child.parent_key===p.key) && (
        <PartTree
          parts={parts}
          projectId={projectId}
          first
          parent={p.key}
          depth={depth+1}
        />
      )}
    </li>)}</ul>
}

function MoveLine({projectId,parent}: {projectId:string;parent:string | null}) {
  const t = useMessages(designMessages)
  const target = useQuery({...partQuery(projectId,parent ?? ''),enabled:parent!==null})
  return (
    <p role="note" dir="auto" className="text-sm font-medium">
      {parent===null ? t('movesTop') : t('movesUnder', { title: target.data?.part.content.title ?? parent })}
    </p>
  )
}
