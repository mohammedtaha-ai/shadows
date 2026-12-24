// One job: one structure: its picture first, then its rules, its versions and the editor.
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { ArrowLeft, Copy, Download, Pencil } from 'lucide-react'
import { useState } from 'react'
import { changeStructure, createStructure, structureKeys, structureQuery, type Structure } from '@/api/structures'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { Nothing, Rows, Section } from '../home/section'
import { contentOf, draftOf, type Draft } from './draft'
import { Editor } from './editor'
import { downloadStructure } from './export-file'
import { NameDialog } from './name-dialog'
import { StructurePicture } from './picture'
import { useCommand } from './use-command'

export function StructurePage() {
  const { structureId } = useParams({ from: '/extensions/structures/$structureId' })
  const { number } = useSearch({ from: '/extensions/structures/$structureId' })
  const query = useQuery(structureQuery(structureId, number))
  return <div className="flex-1 overflow-y-auto">
    <div className="mx-auto max-w-5xl space-y-6 px-4 py-6 sm:px-8 sm:py-8">
      <Link to="/extensions/structures" className="inline-flex items-center gap-1 text-xs text-muted-foreground hover:text-foreground"><ArrowLeft aria-hidden className="size-3.5 rtl:rotate-180" />All structures</Link>
      {query.isPending && <SkeletonContent label="Loading the structure…" layout="form" />}
      {query.error && <ErrorLine error={query.error} />}
      {query.data && <Detail key={structureId} structure={query.data} />}
    </div>
  </div>
}

function Detail({ structure }: { structure: Structure }) {
  const navigate = useNavigate()
  const latest = Math.max(...structure.versions.map(version => version.number))
  const [draft, setDraft] = useState<Draft>()
  const [copying, setCopying] = useState(false)
  const [exportError, setExportError] = useState<Error>()
  const go = (id: string, number?: number) => void navigate({ to: '/extensions/structures/$structureId', params: { structureId: id }, search: { number } })
  const copy = useCommand((command_id, value: { name: string; about: string }) =>
    createStructure({ command_id, ...value, content: structure.content, from: { id: structure.id, number: structure.number } }),
    structureKeys.all, made => { setCopying(false); go(made.id) })
  const rename = useCommand((command_id, value: { archived: boolean }) => changeStructure(structure.id, { command_id, ...value }), structureKeys.all)
  const shown = draft ? contentOf(draft) : structure.content
  return <>
    <header className="flex flex-wrap items-end justify-between gap-3">
      <div className="min-w-0 space-y-1">
        <h1 className="flex flex-wrap items-center gap-2 text-xl font-semibold tracking-tight"><bdi>{structure.name}</bdi>
          <span className="text-sm font-normal text-faint-foreground">v{structure.number}{structure.number !== latest && ` of ${latest}`}</span>
          {structure.shipped && <span className="rounded-full bg-muted px-2 py-0.5 text-2xs font-medium text-muted-foreground">Built in</span>}</h1>
        <p dir="auto" className="max-w-2xl text-sm text-muted-foreground">{structure.about}</p>
      </div>
      <div className="flex flex-wrap gap-2">
        {structure.shipped
          ? <Button onClick={() => { copy.reset(); setCopying(true) }}><Copy aria-hidden />Copy to edit</Button>
          : <>
            {!draft && <Button onClick={() => setDraft(draftOf(structure.content))} disabled={structure.number !== latest}><Pencil aria-hidden />Edit</Button>}
            <Button variant="outline" onClick={() => { copy.reset(); setCopying(true) }}><Copy aria-hidden />Copy</Button>
          </>}
        <Button variant="outline" onClick={() => void downloadStructure(structure.id, structure.name, structure.number).then(() => setExportError(undefined), setExportError)}><Download aria-hidden />Export</Button>
        {!structure.shipped && <Button variant="ghost" onClick={() => rename.mutate({ archived: true })}>Archive</Button>}
      </div>
    </header>
    {exportError && <ErrorLine error={exportError} />}
    {rename.error && <ErrorLine error={rename.error} />}
    {rename.isSuccess && <p role="status" className="text-sm text-muted-foreground">Archived. Projects that use it keep it.</p>}
    <StructurePicture content={shown} label={`${structure.name} picture`} />
    {draft ? <Editor structure={structure} latest={latest} draft={draft} onDraft={setDraft} onCancel={() => setDraft(undefined)}
      onSaved={number => { setDraft(undefined); go(structure.id, number) }} />
      : <div className="grid gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
        <Section title="Rules" count={structure.content.rules.length}>
          {structure.content.rules.length === 0 ? <Nothing>No written rules. The arrows are the rule.</Nothing>
            : <Rows>{structure.content.rules.map(rule => <li key={rule.id} className="flex gap-3 px-4 py-3 text-sm">
              <span className="w-8 shrink-0 pt-0.5 font-mono text-2xs text-faint-foreground"><bdi>{rule.id}</bdi></span>
              <span className="min-w-0 flex-1"><span dir="auto" className="block">{rule.text}</span>
                <span className="text-xs text-muted-foreground"><bdi>{rule.parts.length > 0 ? rule.parts.join(', ') : 'all parts'}</bdi></span></span>
            </li>)}</Rows>}
        </Section>
        <Section title="Versions">
          <Rows>{[...structure.versions].sort((a, b) => b.number - a.number).map(version => <li key={version.number}>
            <button type="button" aria-current={version.number === structure.number ? 'true' : undefined}
              onClick={() => go(structure.id, version.number === latest ? undefined : version.number)}
              className="flex w-full items-baseline gap-3 px-4 py-2.5 text-start text-sm outline-none hover:bg-muted/70 focus-visible:bg-muted aria-[current]:bg-accent/40">
              <span className="font-mono text-xs">v{version.number}</span>
              <span dir="auto" className="min-w-0 flex-1">{version.note || 'No note'}</span>
              <span className="text-xs text-faint-foreground">{new Date(version.created_at).toLocaleDateString()}</span>
            </button></li>)}</Rows>
        </Section>
      </div>}
    <NameDialog open={copying} onClose={() => setCopying(false)} title={`Copy ${structure.name}`} about="The copy is yours to change. The original stays as it is."
      initial={{ name: `${structure.name} copy`, about: structure.about }} action="Copy" busy={copy.isPending} error={copy.error}
      onSubmit={value => copy.mutate(value)} />
  </>
}
