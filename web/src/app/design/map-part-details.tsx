// Read-only layer places, served items and contract inspection.
import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { PartContent } from '@/api/design'
import { visionQuery } from '@/api/design'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'
import { ReadLine } from '../read-line'

/** A child the part groups: a saved part opens on the map, a proposed one is an anchor on its card. */
type GroupedChild = {title:string} & ({part:string} | {anchor:string})

export function MapPartDetails({content,projectId,groups=[]}: {
  content:PartContent;projectId:string;groups?:GroupedChild[]
}) {
  const t = useMessages(designMessages)
  const vision = useQuery(visionQuery(projectId))
  const items = Object.values(vision.data?.content ?? {}).flat()
  const [panel,setPanel] = useState<{title:string;text:string} | null>(null)
  return <div className="space-y-2 text-sm">
    {content.kind && <p>{t('kindLine', { kind: content.kind })}</p>}
    <p>{t('serves', { items: '' })}{(content.serves ?? []).length ? (content.serves ?? []).map(id =>
      <span key={id} title={vision.data === undefined ? undefined : items.find(i => i.id === id)?.text ?? t('removedVisionItem')} className="me-2">{id}</span>) : t('noLinkedItems')}</p>
    {(content.serves ?? []).length > 0 && <ReadLine narrow read={vision} unread={t('servedUnread')} />}
    <p>{t('folderLine', { folder: content.folder || t('none') })}</p>
    {groups.length > 0 ? <p>{t('groups')}{groups.map(group => 'part' in group
      ? <Link key={group.part} to="/projects/$projectId/workspace" params={{projectId}}
        search={{view:'map',part:group.part}} className="me-2 text-accent-line hover:underline"
        dir="auto">{group.title}</Link>
      : <a key={group.anchor} href={`#${group.anchor}`} className="me-2 text-accent-line hover:underline"
        dir="auto">{group.title}</a>)}</p>
      : (content.layers ?? []).length > 0 && <ul aria-label={t('layersOf', { title: content.title })} className="space-y-1">
        {content.layers?.map(layer => <li key={layer.layer} className="break-words">
          <span className="font-medium">{layer.layer}</span> · {layer.not_used != null
            ? t('notUsedReason', { reason: layer.not_used }) : layer.place || t('placeNotRecorded')}
        </li>)}
      </ul>}
    {content.contract && <Button size="sm" variant="secondary" onClick={() => setPanel({
      title:t('contractOf', { title: content.title }),text:`${content.contract?.header ?? ''}\n${content.contract?.rules.join('\n') ?? ''}`,
    })}>{t('viewContract')}</Button>}
    {panel && <aside role="dialog" aria-label={panel.title}
      className="fixed end-0 top-0 z-50 h-screen w-[min(40rem,90vw)] overflow-auto border-s border-border bg-card p-5 text-foreground shadow-xl">
      <Button size="sm" onClick={() => setPanel(null)}>{t('closeInspection')}</Button>
      <h3 className="my-3 font-medium" dir="auto">{panel.title}</h3>
      <pre dir="auto" className="font-mono text-xs whitespace-pre-wrap break-words">{panel.text}</pre>
    </aside>}
  </div>
}
