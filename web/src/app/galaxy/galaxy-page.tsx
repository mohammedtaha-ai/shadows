// One job: the galaxy page — what is shown, what is selected, and how it is narrowed.

import { Rich, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { ChevronRight, LayoutDashboard, List, Orbit, Plus, Sparkles } from 'lucide-react'
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from 'react'
import { galaxyQuery, type GalaxyNode } from '@/api/galaxy'
import { SkeletonContent } from '@/components/ui/skeleton'
import { MapNotices, PartDrawer, useMapApproved } from '../design'
import { ErrorLine } from '../error-line'
import { Finder } from './finder'
import { formFor, storeForm, type Form } from './form'
import { Legend } from './legend'
import { buildModel, CORE_ID, holderOf, pathTo, type Filter, type Model } from './model'
import { HAS_INSIDE } from './open-link'
import { Outline } from './outline'
import { SideCard } from './side-card'

// Three.js is loaded only by those who look at the 3D form, React Flow only by those at the 2D one.
const Stage = lazy(() => import('./stage').then(m => ({ default: m.Stage })))
const Inside = lazy(() => import('./inside/inside').then(m => ({ default: m.Inside })))

const webgl = () => {
  try {
    return document.createElement('canvas').getContext('webgl2') !== null
  } catch {
    return false
  }
}

export function GalaxyPage() {
  const { projectId } = useParams({ from: '/projects/$projectId/galaxy' })
  const query = useQuery(galaxyQuery(projectId))
  const model = useMemo(() => query.data && buildModel(query.data), [query.data])
  return (
    <div className="galaxy-sky relative flex min-h-0 flex-1 flex-col overflow-hidden">
      {model === undefined ? (
        <div className="p-6 pt-16">
          {query.isPending ? <SkeletonContent label={tr('galaxy.loadingTheGalaxy')} /> : <ErrorLine error={query.error!} />}
        </div>
      ) : model.nodes.length === 0 ? (
        <Empty projectId={projectId} name={model.core.title} />
      ) : (
        <Galaxy key={projectId} projectId={projectId} model={model} truncated={query.data!.truncated} />
      )}
    </div>
  )
}

function Galaxy({ projectId, model, truncated }: { projectId: string; model: Model; truncated: boolean }) {
  const search = useSearch({ from: '/projects/$projectId/galaxy' })
  const navigate = useNavigate()
  const [filter, setFilter] = useState<Filter>({ kinds: new Set(), states: new Set() })
  const [supported] = useState(webgl)
  const form = formFor(search.view, supported)
  const selected = search.node !== undefined && model.byId.has(search.node) ? search.node : null
  const inside = search.in !== undefined && model.byId.has(search.in) ? search.in : CORE_ID
  const [focus, setFocus] = useState({ id: selected, nonce: 0 })
  // What the part form is open on: a part to change, or a new one.
  const [editing, setEditing] = useState<{ part?: string; inside: string | null } | null>(null)
  const frame = useRef<HTMLDivElement>(null)
  const size = useSize(frame)
  const approved = useMapApproved(projectId)
  const diving = useRef<number>(undefined)
  useEffect(() => () => window.clearTimeout(diving.current), [])

  const change = (next: { node?: string; in?: string; view?: Form }) => {
    void navigate({ to: '.', search: previous => ({ ...previous, ...next }), replace: !('in' in next) })
  }
  /** Picked from outside the drawing, so the drawing moves to wherever the node is drawn. */
  const select = (id: string | null) => {
    const to = id === null ? CORE_ID : holderOf(model, id)
    change(id === null ? { node: undefined } : { node: id, in: to === CORE_ID ? undefined : to })
    setFocus(f => ({ id, nonce: f.nonce + 1 }))
  }
  const goInside = (id: string) => change({ view: '2d', in: id === CORE_ID ? undefined : id, node: id === CORE_ID ? undefined : id })
  const open = (id: string) => {
    const node = model.byId.get(id)
    if (!node) return
    if (node.id === CORE_ID || HAS_INSIDE.has(node.kind)) goInside(node.id)
    else openPage(node)
  }
  const openPage = (node: GalaxyNode) => {
    const { workflow_id: workflowId, version, task } = node.ref
    if (node.kind === 'task' && workflowId && version != null && task != null) {
      void navigate({ to: '/projects/$projectId/workflows/$workflowId/versions/$version/tasks/$task', params: { projectId, workflowId, version: String(version), task: String(task) } })
    } else if (node.kind === 'plan' && workflowId) {
      void navigate({ to: '/projects/$projectId/workflows/$workflowId', params: { projectId, workflowId } })
    }
  }
  // In 3D the camera reaches the part first, then its drawing takes over.
  const dive = (id: string) => {
    setFocus(f => ({ id, nonce: f.nonce + 1 }))
    window.clearTimeout(diving.current)
    diving.current = window.setTimeout(() => goInside(id), 550)
  }

  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || editing) return
      if (selected !== null) change({ node: undefined })
      else if (form === '2d' && inside !== CORE_ID) goInside(pathTo(model, inside).at(-2)!.id)
    }
    window.addEventListener('keydown', press)
    return () => window.removeEventListener('keydown', press)
  })

  const node = selected === null ? undefined : model.byId.get(selected)
  const narrow = size.width < 640
  const covered = node ? { side: narrow ? 0 : 332, bottom: narrow ? size.height * 0.48 : 80 } : { side: 0, bottom: 84 }
  const at = selected ?? (form === '2d' ? inside : null)
  const trail = at === null || at === CORE_ID ? [model.core]
    : pathTo(model, form === '2d' && inside !== CORE_ID ? inside : at)
  const places = model.nodes.filter(n => n.kind === 'part' && n.ref.part_id).map(n => ({
    id: n.ref.part_id!, title: n.title, parent: (n.parent && model.byId.get(n.parent)?.ref.part_id) || null,
  }))
  const under = model.byId.get(form === '2d' ? inside : selected ?? CORE_ID)?.ref.part_id ?? null

  const notes = (
    <>
      {!supported && <p className="mb-1.5 text-xs text-muted-foreground">{tr('galaxy.thisBrowserCannotDrawIn3dSo')}</p>}
      {truncated && <p className="mb-1.5 text-xs text-warning">{tr('galaxy.onlyPartOfThisLargeProjectIs')}</p>}
      <Legend model={model} filter={filter} onFilter={setFilter} />
    </>
  )
  const forms: { id: Form; label: string; icon: typeof Orbit }[] = [
    ...(supported ? [{ id: '3d' as const, label: '3D', icon: Orbit }] : []),
    { id: '2d', label: '2D', icon: LayoutDashboard }, { id: 'list', label: tr('galaxy.list'), icon: List },
  ]

  return (
    <div ref={frame} className="relative min-h-0 flex-1">
      <header className="pointer-events-none absolute inset-x-0 top-0 z-30 flex items-center gap-2 p-3 *:pointer-events-auto max-sm:flex-wrap">
        <nav aria-label={tr('galaxy.whereYouAre')} className="flex min-w-0 items-center gap-0.5 overflow-x-auto [scrollbar-width:none] rounded-xl border border-border/60 bg-card/75 px-2 py-1 text-xs max-sm:order-2 max-sm:w-full">
          {trail.map((step, i) => (
            <span key={step.id} className={`flex items-center gap-0.5 ${i === trail.length - 1 ? 'shrink-0' : 'min-w-8'}`}>
              {i > 0 && <ChevronRight aria-hidden className="size-3 shrink-0 text-faint-foreground" />}
              <button type="button" onClick={() => form === '2d' ? goInside(step.id) : select(step.id === CORE_ID ? null : step.id)}
                aria-current={i === trail.length - 1 ? 'location' : undefined}
                className="max-w-40 truncate rounded-md px-1.5 py-0.5 text-muted-foreground hover:text-foreground aria-[current=location]:font-semibold aria-[current=location]:text-foreground">
                <bdi>{step.title}</bdi>
              </button>
            </span>
          ))}
        </nav>
        <div className="ms-auto flex min-w-0 shrink-0 items-center gap-2 max-sm:order-1 max-sm:w-full">
          <Finder model={model} onPick={select} />
          {approved && (
            <button type="button" onClick={() => setEditing({ inside: under })} aria-label={tr('galaxy.addPart')} title={tr('galaxy.addPart')}
              className="flex h-8 shrink-0 items-center gap-1.5 rounded-xl border border-border bg-card/80 px-2.5 text-xs font-medium text-muted-foreground hover:text-foreground">
              <Plus aria-hidden className="size-3.5" /><span className="max-md:hidden">{tr('galaxy.addPart')}</span>
            </button>
          )}
          <div role="group" aria-label={tr('galaxy.shownAs')} className="flex h-8 shrink-0 items-center gap-0.5 rounded-xl border border-border bg-card/80 p-0.5">
            {forms.map(({ id, label, icon: Icon }) => (
              <button key={id} type="button" aria-pressed={form === id}
                onClick={() => { storeForm(id); change({ view: id }) }}
                className="flex h-full items-center gap-1 rounded-lg px-2 text-xs font-medium text-muted-foreground hover:text-foreground aria-pressed:bg-accent aria-pressed:text-accent-foreground">
                <Icon aria-hidden className="size-3.5 max-sm:hidden" />{label}
              </button>
            ))}
          </div>
        </div>
      </header>
      {form === '3d' && (
        <div className="pointer-events-none absolute top-14 start-3 z-20 flex max-w-sm flex-col items-start gap-2 max-sm:top-24 max-sm:end-3">
          <MapNotices projectId={projectId} whole={trail.length === 1} />
        </div>
      )}
      {form === 'list' ? (
        // The list scrolls above the filters, clear of the card.
        <div className={`flex h-full flex-col ${node ? 'sm:pe-84 max-sm:pb-[48%]' : ''}`}>
          <div className="flex flex-wrap gap-2 px-3 pt-14 empty:hidden max-sm:pt-24"><MapNotices projectId={projectId} whole={trail.length === 1} /></div>
          <Outline model={model} filter={filter} selected={selected} onSelect={select} />
          <div className="shrink-0 p-3">{notes}</div>
        </div>
      ) : form === '2d' ? (
        <div className={`flex h-full flex-col pt-14 max-sm:pt-24 ${node ? 'sm:pe-84 max-sm:pb-[48%]' : ''}`}>
          <div className="flex shrink-0 flex-wrap items-start gap-2 px-3 pb-2 empty:hidden"><MapNotices projectId={projectId} whole={trail.length === 1} /></div>
          <div className="min-h-0 flex-1">
            <Suspense fallback={<div className="p-6"><SkeletonContent label={tr('galaxy.drawingTheInside')} layout="graph" /></div>}>
              <Inside projectId={projectId} model={model} scope={inside} selected={selected} filter={filter}
                // Room is kept for the card, so opening it never lays the drawing out again.
                width={Math.round(Math.max(300, Math.min(1080, size.width - (narrow ? 24 : 368))))}
                onSelect={id => change({ node: id })} onOpen={open} />
            </Suspense>
          </div>
          <div className="shrink-0 px-3 py-2 max-sm:hidden">{notes}</div>
        </div>
      ) : (
        <>
          <Suspense fallback={<div className="p-6 pt-16"><SkeletonContent label={tr('galaxy.loadingTheGalaxy')} /></div>}>
            <Stage model={model} filter={filter} selected={selected} focus={focus} covered={covered}
              onPick={id => { change({ node: id ?? undefined }); setFocus(f => ({ id, nonce: f.nonce + 1 })) }}
              onOpen={id => { const n = model.byId.get(id); if (n && HAS_INSIDE.has(n.kind)) dive(id); else open(id) }} />
          </Suspense>
          <div className={`absolute bottom-0 start-0 z-10 max-w-full p-3 ${node ? 'max-sm:hidden sm:max-w-[calc(100%-21rem)]' : ''}`}>{notes}</div>
        </>
      )}
      {node && <SideCard projectId={projectId} model={model} node={node} onSelect={select}
        inside={form === '2d' ? inside : null} onOpen={form === '3d' ? dive : undefined}
        onEdit={part => setEditing({ part, inside: null })}
        onClose={() => change({ node: undefined })} />}
      {editing && <PartDrawer projectId={projectId} partId={editing.part} inside={editing.inside} places={places} onClose={() => setEditing(null)} />}
    </div>
  )
}

function useSize(ref: React.RefObject<HTMLDivElement | null>) {
  const [size, setSize] = useState({ width: window.innerWidth, height: window.innerHeight })
  useEffect(() => {
    const element = ref.current
    if (!element || typeof ResizeObserver === 'undefined') return
    const watcher = new ResizeObserver(([entry]) => {
      const { width, height } = entry!.contentRect
      if (width > 0) setSize({ width, height })
    })
    watcher.observe(element)
    return () => watcher.disconnect()
  }, [ref])
  return size
}

function Empty({ projectId, name }: { projectId: string; name: string }) {
  return (
    <div className="flex flex-1 items-center justify-center p-6">
      <div className="surface-panel max-w-md space-y-4 rounded-2xl p-8 text-center">
        <Sparkles aria-hidden className="mx-auto size-8 text-accent-line" />
        <h1 className="text-lg font-semibold text-foreground"><Rich text="galaxy.theGalaxyOfIsStillEmpty" values={{ name }} parts={{ bdi: <bdi /> }} /></h1>
        <p className="text-sm text-muted-foreground">
          {tr('galaxy.itsPartsBecomeSolarSystemsItsFeatures')}
        </p>
        <div className="flex flex-wrap justify-center gap-2 text-sm font-medium">
          <Link to="/projects/$projectId/new" params={{ projectId }} className="rounded-xl bg-primary px-4 py-2 text-primary-foreground hover:bg-primary/90">
            {tr('galaxy.talkToThePlanner')}
          </Link>
          <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'vision' }}
            className="rounded-xl border border-border px-4 py-2 text-foreground hover:bg-accent-line/10">
            {tr('galaxy.writeTheVision')}
          </Link>
        </div>
      </div>
    </div>
  )
}
