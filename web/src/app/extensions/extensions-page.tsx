import { getRouteApi, useNavigate } from '@tanstack/react-router'
import { cn } from 'cn'
import { useCallback } from 'react'
import type { NativeCli, NativeTab } from '@/api/native-extensions'
import { CatalogSearch } from './catalog-search'
import { Marketplace } from './marketplace'

const route = getRouteApi('/extensions')

const CLI_NAMES: Record<NativeCli, string> = { 'claude-code': 'Claude Code', codex: 'Codex' }
const CLIS: NativeCli[] = ['claude-code', 'codex']
const TABS: { id: Extract<NativeTab, 'marketplace' | 'installed'>; label: string }[] = [
  { id: 'marketplace', label: 'Marketplace' },
  { id: 'installed', label: 'Installed' },
]

export function ExtensionsPage() {
  const { cli = 'claude-code', tab, q = '' } = route.useSearch()
  const navigate = useNavigate({ from: '/extensions' })
  const shownTab = tab === 'installed' ? 'installed' : 'marketplace'
  const change = useCallback((next: { cli?: NativeCli; tab?: NativeTab; q?: string }) => {
    void navigate({ search: previous => ({ ...previous, ...next }), replace: true })
  }, [navigate])
  const setQuery = useCallback((value: string) => change({ q: value.trim() === '' ? undefined : value }), [change])

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-4xl space-y-5 px-6 py-8">
        <header className="space-y-1">
          <h1 className="text-base font-medium">Extensions</h1>
          <p className="text-xs text-faint-foreground">Plugins, skills and MCP servers as {CLI_NAMES[cli]} lists them.</p>
        </header>
        <div role="group" aria-label="Command line" className="flex flex-wrap gap-2">
          {CLIS.map(id => (
            <button
              key={id}
              type="button"
              aria-pressed={cli === id}
              onClick={() => change({ cli: id })}
              className={cn(
                'rounded-md border px-3 py-1 text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
                cli === id ? 'border-foreground font-medium' : 'border-border text-muted-foreground hover:text-foreground',
              )}
            >
              {CLI_NAMES[id]}
            </button>
          ))}
        </div>
        <div role="tablist" aria-label="Catalog" className="flex gap-1 border-b border-border">
          {TABS.map(({ id, label }, index) => (
            <button
              key={id}
              type="button"
              role="tab"
              id={`extensions-tab-${id}`}
              aria-selected={shownTab === id}
              aria-controls="extensions-panel"
              tabIndex={shownTab === id ? 0 : -1}
              onClick={() => change({ tab: id })}
              onKeyDown={event => {
                if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
                event.preventDefault()
                const next = TABS[(index + (event.key === 'ArrowRight' ? 1 : TABS.length - 1)) % TABS.length]!
                change({ tab: next.id })
                document.getElementById(`extensions-tab-${next.id}`)?.focus()
              }}
              className={cn(
                '-mb-px border-b-2 px-3 py-2 text-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
                shownTab === id ? 'border-foreground font-medium' : 'border-transparent text-muted-foreground hover:text-foreground',
              )}
            >
              {label}
            </button>
          ))}
        </div>
        <div role="tabpanel" id="extensions-panel" aria-labelledby={`extensions-tab-${shownTab}`} className="space-y-4">
          <CatalogSearch value={q} label={`Search ${CLI_NAMES[cli]} extensions`} onChange={setQuery} />
          {/* A provider or search change is a new query key, so another provider's late answer lands in its own cache. */}
          <Marketplace key={`${cli}:${shownTab}`} cli={cli} name={CLI_NAMES[cli]} tab={shownTab} q={q} onClear={() => setQuery('')} />
        </div>
      </div>
    </div>
  )
}
