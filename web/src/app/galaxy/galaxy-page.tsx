// One job: the galaxy page — what is shown, what is selected, and how it is narrowed.

import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { ChevronRight, List, Orbit, Sparkles } from 'lucide-react'
import { useEffect, useMemo, useRef, useState } from 'react'
import { galaxyQuery } from '@/api/galaxy'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { Finder } from './finder'
import { Legend } from './legend'
import { buildModel, CORE_ID, pathTo, type Filter, type Model } from './model'
import { Outline } from './outline'
import { SideCard } from './side-card'
import { Stage } from './stage'
import { useLocale, useMessages } from '@/i18n'
import { galaxyMessages } from './messages'

const webgl = () => {
  try {
    return document.createElement('canvas').getContext('webgl2') !== null
  } catch {
    return false
  }
}

export function GalaxyPage() {
  const t = useMessages(galaxyMessages)
  const { projectId } = useParams({ from: '/projects/$projectId/galaxy' })
  const query = useQuery(galaxyQuery(projectId))
  const model = useMemo(() => query.data && buildModel(query.data), [query.data])
  return (
    <div className="galaxy-sky relative flex min-h-0 flex-1 flex-col overflow-hidden">
      {model === undefined ? (
        <div className="p-6">
          {query.isPending ? <SkeletonContent label={t('loading')} /> : <ErrorLine error={query.error!} />}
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
  const t = useMessages(galaxyMessages)
  const search = useSearch({ from: '/projects/$projectId/galaxy' })
  const { direction } = useLocale()
  const navigate = useNavigate()
  const [filter, setFilter] = useState<Filter>({ kinds: new Set(), states: new Set() })
  const [supported] = useState(webgl)
  const list = !supported || search.view === 'list'
  const selected = search.node !== undefined && model.byId.has(search.node) ? search.node : null
  const [focus, setFocus] = useState({ id: selected, nonce: 0 })
  const frame = useRef<HTMLDivElement>(null)
  const size = useSize(frame)

  const change = (next: { node?: string; view?: 'list' }) => {
    void navigate({ to: '.', search: previous => ({ ...previous, ...next }), replace: true })
  }
  const select = (id: string | null) => {
    change({ node: id ?? undefined })
    setFocus(f => ({ id, nonce: f.nonce + 1 }))
  }

  useEffect(() => {
    if (selected === null) return
    const press = (e: KeyboardEvent) => { if (e.key === 'Escape') select(null) }
    window.addEventListener('keydown', press)
    return () => window.removeEventListener('keydown', press)
  })

  const node = selected === null ? undefined : model.byId.get(selected)
  const narrow = size.width < 640
  // The card lies at the end of the line: on the right in English, on the left in Arabic.
  const covered = node ? { side: narrow ? 0 : direction === 'rtl' ? -332 : 332, bottom: narrow ? size.height * 0.48 : 80 } : { side: 0, bottom: 84 }
  const trail = selected === null ? [model.core] : pathTo(model, selected)

  const notes = (
    <>
      {!supported && <p className="mb-1.5 text-xs text-muted-foreground">{t('noWebgl')}</p>}
      {truncated && <p className="mb-1.5 text-xs text-warning">{t('truncated')}</p>}
      <Legend model={model} filter={filter} onFilter={setFilter} />
    </>
  )

  return (
    <div ref={frame} className="relative min-h-0 flex-1">
      <header className="pointer-events-none absolute inset-x-0 top-0 z-30 flex items-center gap-2 p-3 *:pointer-events-auto max-sm:flex-wrap">
        <nav aria-label={t('whereYouAre')} className="flex min-w-0 items-center gap-0.5 overflow-x-auto [scrollbar-width:none] rounded-xl border border-border/60 bg-card/75 px-2 py-1 text-xs backdrop-blur-sm max-sm:order-2 max-sm:w-full">
          {trail.map((step, i) => (
            <span key={step.id} className={`flex items-center gap-0.5 ${i === trail.length - 1 ? 'shrink-0' : 'min-w-8'}`}>
              {i > 0 && <ChevronRight aria-hidden className="size-3 shrink-0 text-faint-foreground rtl:-scale-x-100" />}
              <button type="button" onClick={() => select(step.id === CORE_ID ? null : step.id)}
                aria-current={i === trail.length - 1 ? 'location' : undefined}
                className="max-w-40 truncate rounded-md px-1.5 py-0.5 text-muted-foreground hover:text-foreground aria-[current=location]:font-semibold aria-[current=location]:text-foreground">
                <bdi>{step.title}</bdi>
              </button>
            </span>
          ))}
        </nav>
        <div className="ms-auto flex shrink-0 items-center gap-2 max-sm:order-1 max-sm:w-full">
          <Finder model={model} onPick={select} />
          {supported && (
            <button type="button" onClick={() => change({ view: list ? undefined : 'list' })}
              className="flex h-8 shrink-0 items-center gap-1.5 rounded-xl border border-border bg-card/80 px-2.5 text-xs font-medium text-muted-foreground backdrop-blur-sm hover:text-foreground">
              {list ? <Orbit aria-hidden className="size-3.5" /> : <List aria-hidden className="size-3.5" />}
              {list ? t('galaxyView') : t('listView')}
            </button>
          )}
        </div>
      </header>
      {list ? (
        // The list scrolls above the filters, clear of the card.
        <div className={`flex h-full flex-col ${node ? 'sm:pe-84 max-sm:pb-[48%]' : ''}`}>
          <Outline model={model} filter={filter} selected={selected} onSelect={select} />
          <div className="shrink-0 p-3">{notes}</div>
        </div>
      ) : (
        <>
          <Stage model={model} filter={filter} selected={selected} focus={focus} covered={covered} onPick={select} />
          <div className={`absolute bottom-0 start-0 z-10 max-w-full p-3 ${node ? 'max-sm:hidden sm:max-w-[calc(100%-21rem)]' : ''}`}>{notes}</div>
        </>
      )}
      {node && <SideCard projectId={projectId} model={model} node={node} onSelect={select} onClose={() => select(null)} />}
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
  const t = useMessages(galaxyMessages)
  return (
    <div className="flex flex-1 items-center justify-center p-6">
      <div className="surface-panel max-w-md space-y-4 rounded-2xl p-8 text-center">
        <Sparkles aria-hidden className="mx-auto size-8 text-accent-line" />
        <h1 className="text-lg font-semibold text-foreground" dir="auto">{t('emptyTitle', { name })}</h1>
        <p className="text-sm text-muted-foreground">
          {t('emptyAbout')}
        </p>
        <div className="flex flex-wrap justify-center gap-2 text-sm font-medium">
          <Link to="/projects/$projectId/new" params={{ projectId }} className="rounded-xl bg-primary px-4 py-2 text-primary-foreground hover:bg-primary/90">
            {t('talk')}
          </Link>
          <Link to="/projects/$projectId/workspace" params={{ projectId }} search={{ view: 'vision' }}
            className="rounded-xl border border-border px-4 py-2 text-foreground hover:bg-accent-line/10">
            {t('writeVision')}
          </Link>
        </div>
      </div>
    </div>
  )
}
