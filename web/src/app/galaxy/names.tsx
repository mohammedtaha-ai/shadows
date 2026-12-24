// One job: the names floating over the scene, most important first. HTML, so Arabic is shaped by the browser.

import type { GalaxyNode } from '@/api/galaxy'
import { useLocale } from '@/i18n'
import { SMALLEST } from './naming'
import { StateDot } from './state-dot'
import { useGalaxyWords } from './words'

export function Names({ nodes, selected, hovered }: { nodes: GalaxyNode[]; selected: string | null; hovered: string | null }) {
  const { direction } = useLocale()
  const words = useGalaxyWords()
  return nodes.map(node => {
    const sun = node.kind === 'part' || node.kind === 'project'
    const forced = node.id === selected || node.id === hovered
    return (
      <div key={node.id} data-id={node.id} data-forced={forced} data-min={SMALLEST[node.kind] ?? 4.5}
        className={`invisible absolute start-0 top-0 max-w-44 rounded-lg px-1.5 py-0.5 text-center whitespace-nowrap ${
          forced ? 'z-10 border border-accent-line/50 bg-card text-foreground shadow-lg'
            : sun ? 'bg-card/55 text-foreground backdrop-blur-[2px]' : 'bg-card/45 text-muted-foreground'
        } ${sun ? 'text-xs font-semibold' : 'text-2xs'}`}>
        <span dir="auto" className="block truncate">{node.title}</span>
        {node.id === hovered && (
          <span dir={direction} className="flex items-center justify-center gap-1.5 text-2xs font-normal text-muted-foreground">
            <StateDot state={node.state} className="size-1.5" />{words.kind(node.kind)} · {words.state(node.state)}
          </span>
        )}
      </div>
    )
  })
}
