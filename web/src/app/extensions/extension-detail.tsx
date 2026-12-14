import { useQuery } from '@tanstack/react-query'
import { ArrowLeft, Check, LockKeyhole, Package } from 'lucide-react'
import { type NativeCli, type NativeItem, nativeDetailQuery } from '@/api/native-extensions'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { ComponentList } from './component-list'
import { ChangeReview } from './change-review'
import { NativeAccessEditor } from './native-access-editor'
import type { NativeRole } from '@/api/native-access'

export type DetailProps = {
  returnToAgent?: () => void
  target?: { projectId: string; projectName: string; profile?: string; role?: NativeRole }
  cli: NativeCli
  /** The opaque key Core gave the row. */
  item: string
  /** What Back returns to, as the person sees it: the catalog tab, or the package this opened from. */
  backLabel: string
  onBack: () => void
  onOpen: (key: string) => void
}

const KIND: Record<NativeItem['kind'], string> = { plugin: 'Plugin', skill: 'Skill', mcp: 'MCP server' }
const SCOPE: Record<NativeItem['scope'], string> = { user: 'User', project: 'Project', local: 'Local', profile: 'Profile', unknown: 'Unknown' }
const STATUS: Record<NativeItem['availability'], string> = { ready: 'Ready', setup_required: 'Needs setup', unknown: 'Unknown' }

function BackButton({ label, onBack }: { label: string; onBack: () => void }) {
  return (
    <Button type="button" variant="ghost" size="sm" aria-label={`Back to ${label}`} onClick={onBack} className="-ml-2">
      <ArrowLeft aria-hidden className="size-3.5" />
      {label}
    </Button>
  )
}

/** The provider owns installation. The person reviews each change here. */
export function ExtensionDetail({ cli, item, backLabel, onBack, onOpen, target, returnToAgent }: DetailProps) {
  const detail = useQuery(nativeDetailQuery(cli, item))
  const verified = !detail.isError && detail.data?.item.key === item ? detail.data : undefined
  const profileId = target?.profile ?? verified?.profile_id
  const editor = target && profileId && <NativeAccessEditor {...target} cli={cli} item={item}
    profileId={profileId} detail={verified} cancel={returnToAgent ?? onBack} onSaved={returnToAgent} />

  if (detail.isError) {
    // A failed read hides any earlier answer: its actions may no longer be true.
    return (
      <div className="space-y-4">
        <BackButton label={backLabel} onBack={onBack} />
        {editor}
        <section role="alert" aria-label="Extension unavailable" className="space-y-3">
          <h2 className="text-sm font-medium">Extension unavailable</h2>
          <p className="text-xs text-muted-foreground">
            Core could not read this extension. Back keeps your place in the list; Retry reads it again.
          </p>
          <ErrorLine error={detail.error} />
          <ChangeReview cli={cli} item={item} />
          <Button type="button" variant="outline" size="sm" disabled={detail.isFetching} onClick={() => { void detail.refetch() }}>
            Retry
          </Button>
        </section>
      </div>
    )
  }
  if (detail.data === undefined) {
    return (
      <div className="space-y-4">
        <BackButton label={backLabel} onBack={onBack} />
        <SkeletonContent label="Loading extension…" layout="rows" />
      </div>
    )
  }

  const { item: shown, components, inventory, impact, reason, profile_label } = detail.data
  const provider = cli === 'codex' ? 'Codex' : 'Claude Code'
  const skills = components.filter(component => component.kind === 'skill')
  const servers = components.filter(component => component.kind === 'mcp')
  const others = components.filter(component => component.kind === 'plugin')
  const facts: [string, string][] = [
    ['Command line', provider],
    ['Source', shown.marketplace],
    ...(shown.version != null ? [['Version', shown.version] as [string, string]] : []),
    ['Scope', SCOPE[shown.scope]],
    ['Status', shown.installed ? 'Installed' : 'Not installed'],
    ['Availability', STATUS[shown.availability]],
    ['Profile', profile_label],
  ]

  return (
    <div className="space-y-5">
      <BackButton label={backLabel} onBack={onBack} />
      <header className="flex flex-wrap items-center gap-3 border-b border-border pb-5">
        <span aria-hidden className="flex size-12 shrink-0 items-center justify-center rounded-2xl bg-muted text-lg font-medium text-muted-foreground">
          {[...shown.name.trim()][0]?.toUpperCase() ?? '?'}
        </span>
        <div className="min-w-0 flex-1 basis-40">
          <h2 dir="auto" className="break-words text-lg font-medium">{shown.name}</h2>
          <p dir="auto" className="text-xs text-muted-foreground">{shown.description}</p>
        </div>
        {shown.installed && (
          <span className="inline-flex items-center gap-1 text-xs text-muted-foreground">
            <Check aria-hidden className="size-3.5" />
            Installed
          </span>
        )}
      </header>

      {editor}
      {!target?.role && verified && (!target?.profile || target.profile === verified.profile_id) &&
        <ChangeReview key={detail.data.profile_id} cli={cli} item={item} detail={detail.data} />}
      <section className="surface-panel flex gap-3 rounded-lg p-4">
        <Package aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
        <div className="min-w-0 space-y-1">
          <p className="text-sm font-medium">{provider} · {KIND[shown.kind]}</p>
          <p className="text-xs text-muted-foreground">
            {shown.parent_key != null ? 'Included with a package. Updates follow it.' : `Installation and updates stay in ${provider}.`}
          </p>
          {shown.parent_key != null && (
            <Button type="button" variant="outline" size="sm" onClick={() => onOpen(shown.parent_key!)}>
              Open the package
            </Button>
          )}
        </div>
      </section>

      <section className="surface-panel flex gap-3 rounded-lg p-4">
        <LockKeyhole aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
        <div className="min-w-0 space-y-1">
          <p className="text-sm font-medium">Managed by {provider}</p>
          <p dir="auto" className="text-xs text-muted-foreground">{impact}</p>
        </div>
      </section>

      {shown.reason != null && <p dir="auto" role="status" className="text-xs text-muted-foreground">{shown.reason}</p>}
      {reason != null && <p dir="auto" role="status" className="text-xs text-muted-foreground">{reason}</p>}

      <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1.5 text-xs">
        {facts.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-faint-foreground">{label}</dt>
            <dd dir="auto" className="min-w-0 break-words">{value}</dd>
          </div>
        ))}
      </dl>

      {shown.kind === 'plugin' && (inventory === 'unknown'
        ? (
          <section role="status" aria-label="Inventory unavailable" className="space-y-1">
            <h2 className="text-sm font-medium">Inventory unavailable</h2>
            <p className="text-xs text-muted-foreground">
              {provider} did not list what this package includes, so Shadows shows no component list and offers no access for it.
            </p>
          </section>
        )
        : components.length === 0
          ? <p className="text-xs text-muted-foreground">This package includes no skills or MCP servers.</p>
          : (
            <div className="space-y-5">
              <ComponentList title="Included skills" items={skills} onOpen={onOpen} />
              <ComponentList title="Included MCP servers" items={servers} onOpen={onOpen} />
              <ComponentList title="Included packages" items={others} onOpen={onOpen} />
            </div>
          ))}
    </div>
  )
}
