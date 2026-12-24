// One job: the library of structures: what each looks like, who uses it, and how to get a new one.
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { Archive, Copy, Download, FileUp, Plus } from 'lucide-react'
import { useRef, useState } from 'react'
import {
  changeStructure, createStructure, importStructure, structureKeys, structureQuery, structuresQuery,
  type StructureContent, type StructureSummary,
} from '@/api/structures'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { Nothing } from '../home/section'
import { downloadStructure } from './export-file'
import { MiniPicture } from './mini-picture'
import { NameDialog } from './name-dialog'
import { TakeFromProject } from './take-from-project'
import { useCommand } from './use-command'

const STARTER: StructureContent = { parts: [{ name: 'app', owns: 'The application', presence: 'required', holds: ['table', 'screen'], layerless: false,
  layers: [{ id: 'main', role: 'Starts the program', required: true, may_use: [] }] }], rules: [] }

export function StructuresPage() {
  const list = useQuery(structuresQuery)
  const client = useQueryClient()
  const navigate = useNavigate()
  const file = useRef<HTMLInputElement>(null)
  const [naming, setNaming] = useState<{ copy?: StructureSummary }>()
  const open = (id: string) => void navigate({ to: '/extensions/structures/$structureId', params: { structureId: id } })
  const create = useCommand(async (command_id, value: { name: string; about: string; copy?: string }) => {
    if (value.copy === undefined) return createStructure({ command_id, name: value.name, about: value.about, content: STARTER })
    const source = await client.fetchQuery(structureQuery(value.copy))
    return createStructure({ command_id, name: value.name, about: value.about, content: source.content, from: { id: source.id, number: source.number } })
  }, structureKeys.all, made => { setNaming(undefined); open(made.id) })
  const upload = useCommand((command_id, value: { yaml: string }) => importStructure({ command_id, yaml: value.yaml }),
    structureKeys.all, made => open(made.id))
  const archive = useCommand((command_id, value: { id: string; archived: boolean }) => changeStructure(value.id, { command_id, archived: value.archived }),
    structureKeys.all)
  const [archivedShown, setArchivedShown] = useState(false)
  const all = list.data ?? []
  const shown = all.filter(item => item.archived === archivedShown)
  const archivedCount = all.filter(item => item.archived).length
  return <div className="flex-1 overflow-y-auto">
    <div className="mx-auto max-w-5xl space-y-6 px-4 py-6 sm:px-8 sm:py-8">
      <header className="flex flex-wrap items-end justify-between gap-3">
        <div className="space-y-1">
          <h1 className="text-xl font-semibold tracking-tight">Structures</h1>
          <p className="max-w-xl text-sm text-muted-foreground">How a project's code is divided, and which piece may use which. Agents are held to the one a project chooses.</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => { create.reset(); setNaming({}) }}><Plus aria-hidden />New</Button>
          <TakeFromProject />
          <Button variant="outline" onClick={() => file.current?.click()} disabled={upload.isPending}><FileUp aria-hidden />Import a file</Button>
          <input ref={file} type="file" accept=".yaml,.yml" aria-label="Structure file" className="hidden"
            onChange={event => {
              const picked = event.target.files?.[0]
              event.target.value = ''
              void picked?.text().then(yaml => upload.mutate({ yaml }))
            }} />
        </div>
      </header>
      {upload.error && <ErrorLine error={upload.error} />}
      {archive.error && <ErrorLine error={archive.error} />}
      {list.isPending && <SkeletonContent label="Loading structures…" />}
      {list.error && <ErrorLine error={list.error} />}
      {list.data !== undefined && shown.length === 0 && <Nothing>{archivedShown ? 'Nothing is archived.' : 'No structures yet. Start a new one or import a file.'}</Nothing>}
      <ul className="grid gap-4 sm:grid-cols-2">
        {shown.map(item => <Card key={item.id} item={item}
          onCopy={() => { create.reset(); setNaming({ copy: item }) }}
          onArchive={() => archive.mutate({ id: item.id, archived: !item.archived })} />)}
      </ul>
      {(archivedCount > 0 || archivedShown) && <button type="button" className="text-xs text-muted-foreground underline" onClick={() => setArchivedShown(!archivedShown)}>
        {archivedShown ? 'Back to the library' : `Archived (${archivedCount})`}</button>}
      <NameDialog open={naming !== undefined} onClose={() => setNaming(undefined)}
        title={naming?.copy ? `Copy ${naming.copy.name}` : 'New structure'}
        about={naming?.copy ? 'The copy is yours to change. The original stays as it is.' : 'Starts with one part and one layer for you to shape.'}
        initial={{ name: naming?.copy ? `${naming.copy.name} copy` : '', about: naming?.copy?.about ?? '' }}
        action={naming?.copy ? 'Copy' : 'Create'} busy={create.isPending} error={create.error}
        onSubmit={value => create.mutate({ ...value, copy: naming?.copy?.id })} />
    </div>
  </div>
}

const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? '' : 's'}`

function Card({ item, onCopy, onArchive }: { item: StructureSummary; onCopy: () => void; onArchive: () => void }) {
  const detail = useQuery(structureQuery(item.id))
  const exporting = useState<Error>()
  return <li className="surface-panel flex flex-col overflow-hidden rounded-2xl">
    <Link to="/extensions/structures/$structureId" params={{ structureId: item.id }} className="block grow space-y-3 p-4 outline-none transition-colors hover:bg-muted/40 focus-visible:bg-muted/60">
      <div className="grid h-24 place-items-center">{detail.data && <MiniPicture content={detail.data.content} />}</div>
      <div className="space-y-1">
        <p className="flex flex-wrap items-center gap-2"><bdi className="text-base font-semibold">{item.name}</bdi>
          {item.shipped && <span className="rounded-full bg-muted px-2 py-0.5 text-2xs font-medium text-muted-foreground">Built in</span>}
          <span className="text-xs text-faint-foreground">v{item.latest}</span></p>
        <p dir="auto" className="text-sm text-muted-foreground">{item.about}</p>
        <p className="text-xs text-faint-foreground">{plural(item.parts, 'part')} · {plural(item.layers, 'layer')}</p>
        <p className="truncate text-xs text-muted-foreground">{item.used_by.length === 0 ? 'No project uses it' :
          <>Used by {item.used_by.map((project, index) => <span key={project.project_id}>{index > 0 && ', '}<bdi>{project.name}</bdi> (v{project.number})</span>)}</>}</p>
      </div>
    </Link>
    <div className="flex gap-1 border-t border-border/70 px-2 py-1.5">
      <Button size="sm" variant="ghost" onClick={onCopy}><Copy aria-hidden />Copy</Button>
      <Button size="sm" variant="ghost" onClick={() => void downloadStructure(item.id, item.name).then(() => exporting[1](undefined), exporting[1])}><Download aria-hidden />Export</Button>
      {!item.shipped && <Button size="sm" variant="ghost" className="ms-auto" onClick={onArchive}><Archive aria-hidden />{item.archived ? 'Restore' : 'Archive'}</Button>}
    </div>
    {exporting[0] && <ErrorLine error={exporting[0]} />}
  </li>
}
