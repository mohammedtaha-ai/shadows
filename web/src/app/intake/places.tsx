// One job: a place in the code, `path:line`, that opens the project's files at it.
import { tr } from '@/i18n'
import { FileCode2 } from 'lucide-react'
import { usePanels } from '@/app/panels'
import { placeOf } from './words'

export function Places({ at }: { at: readonly string[] }) {
  const { open } = usePanels()
  if (at.length === 0) return null
  return <ul className="flex flex-wrap gap-1.5">{at.map((place, i) => {
    const { path, line } = placeOf(place)
    const folders = path.split('/').slice(0, -1).map((_, n, all) => all.slice(0, n + 1).join('/'))
    return <li key={`${place}:${i}`} className="min-w-0 max-w-full">
      <button type="button" title={tr('intake.showInFiles', { path })} onClick={() => open('files', { open: folders, chosen: path, line })}
        className="flex max-w-full items-center gap-1 rounded-md border border-border bg-muted/40 px-1.5 py-0.5 font-mono text-2xs text-muted-foreground outline-none hover:border-accent-line/50 hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
        <FileCode2 aria-hidden className="size-3 shrink-0" /><bdi dir="ltr" className="truncate">{place}</bdi>
      </button>
    </li>
  })}</ul>
}
