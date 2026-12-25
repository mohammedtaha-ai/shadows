import { SkeletonContent } from '@/components/ui/skeleton'
import { useId, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'
import { cn } from 'cn'
import { extensionsQuery, type ExtensionKind, type McpItem } from '@/api/extensions'
import { Button } from '@/components/ui/button'
import { useLocale, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { ExtensionImport } from './extension-import'
import { ExtensionList } from './extension-list'
import { LibraryItem } from './library-item'
import { McpForm } from './mcp-form'
import { pluginsMessages } from './plugins-messages'

const route = getRouteApi('/extensions/library')

export function PluginsSection() {
  const library = useQuery(extensionsQuery)
  const { kind: asked = 'plugin', item: opened } = route.useSearch()
  const navigate = route.useNavigate()
  // Shown at once; the address follows, and an address opened from the sidebar leads.
  const [kind, show] = useState<ExtensionKind>(asked)
  const [seen, setSeen] = useState<ExtensionKind>(asked)
  if (seen !== asked) { setSeen(asked); show(asked) }
  const setKind = (next: ExtensionKind) => { show(next); void navigate({ search: previous => ({ ...previous, kind: next }), replace: true }) }
  const [adding, setAdding] = useState(false)
  const [editing, setEditing] = useState<McpItem | null>(null)
  const id = useId()
  const t = useMessages(pluginsMessages)
  const { direction } = useLocale()
  const kinds = ['plugin', 'skill', 'mcp'] as const
  if (adding || editing) return kind === 'mcp'
    ? <McpForm item={editing} onDone={() => { setAdding(false); setEditing(null) }} />
    : <ExtensionImport kind={kind} onDone={() => setAdding(false)} />
  if (opened !== undefined && kind !== 'mcp' && library.data !== undefined) return <LibraryItem
    kind={kind}
    item={(kind === 'plugin' ? library.data.plugins : library.data.skills).find(item => item.id === opened)}
    onBack={() => { void navigate({ search: previous => ({ ...previous, item: undefined }) }) }}
  />
  return <div className="space-y-4">
    <div
      role="tablist"
      aria-label={t('libraryLabel')}
      className="flex gap-2"
    >{kinds.map(value => <button
      type="button"
      key={value}
      role="tab"
      id={`${id}-${value}`}
      data-kind={value}
      aria-selected={kind === value}
      aria-controls={`${id}-panel`}
      tabIndex={kind === value ? 0 : -1}
      className={cn(
        'rounded-xl px-3 py-2 text-sm transition-all',
        kind === value ? 'bg-accent font-medium text-accent-foreground' : 'text-muted-foreground hover:text-foreground',
      )}
      onClick={() => setKind(value)}
      onKeyDown={event => {
        if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return
        event.preventDefault()
        const forward = event.key === (direction === 'rtl' ? 'ArrowLeft' : 'ArrowRight')
        const next = event.key === 'Home' ? 'plugin' : event.key === 'End' ? 'mcp' : kinds[(kinds.indexOf(kind) + (forward ? 1 : 2)) % kinds.length]
        setKind(next); event.currentTarget.parentElement?.querySelector<HTMLElement>(`[data-kind="${next}"]`)?.focus()
      }}
    >{value === 'plugin' ? t('plugins') : value === 'skill' ? t('skills') : t('mcpTools')}</button>)}</div>
    <div
      role="tabpanel"
      id={`${id}-panel`}
      aria-labelledby={`${id}-${kind}`}
      className="space-y-4"
    >
      {library.isPending ? <SkeletonContent label={t('loadingLibrary')} /> : library.error ? (
        <div className="space-y-3">
          <ErrorLine error={library.error} />
          <Button
            type="button"
            variant="outline"
            disabled={library.isFetching}
            onClick={() => { void library.refetch() }}
          >
            {t('retry')}
          </Button>
        </div>
      ) : <>
        <Button type="button" onClick={() => setAdding(true)}>
          {kind === 'mcp' ? t('addMcp') : t('add')}
        </Button>
        <ExtensionList
          kind={kind}
          items={kind === 'plugin' ? library.data.plugins : kind === 'skill' ? library.data.skills : library.data.mcp}
          tried={library.data.tried}
          onEdit={setEditing}
          onOpen={kind === 'mcp' ? undefined : item => { void navigate({ search: { kind, item } }) }}
        />
      </>}
    </div>
  </div>
}
