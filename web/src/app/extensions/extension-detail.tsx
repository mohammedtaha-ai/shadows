import { useQuery } from '@tanstack/react-query'
import { ArrowLeft, CircleCheck, LockKeyhole, Package } from 'lucide-react'
import type { ReactNode } from 'react'
import { type NativeCli, type NativeItem, nativeDetailQuery } from '@/api/native-extensions'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { ComponentList } from './component-list'
import { ItemPicture } from './marketplace'
import { ChangeReview } from './change-review'
import { NativeAccessEditor } from './native-access-editor'
import type { NativeRole } from '@/api/native-access'
import { useMessages } from '@/i18n'
import { extensionMessages, type ExtensionKey } from './messages'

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
  /** The project chooser for agent access, shown under the extension's name. */
  chooser?: ReactNode
}

const KIND: Record<NativeItem['kind'], ExtensionKey> = { plugin: 'kindPluginTitle', skill: 'kindSkillTitle', mcp: 'kindMcpTitle' }
const SCOPE: Record<NativeItem['scope'], ExtensionKey> = { user: 'scopeUser', project: 'scopeProject', local: 'scopeLocal', profile: 'scopeProfile', unknown: 'scopeUnknown' }
const STATUS: Record<NativeItem['availability'], ExtensionKey> = { ready: 'statusReady', setup_required: 'statusNeedsSetup', unknown: 'statusUnknown' }

function BackButton({ label, onBack }: { label: string; onBack: () => void }) {
  const t = useMessages(extensionMessages)
  return (
    <Button type="button" variant="ghost" size="sm" aria-label={t('backTo', { label })} onClick={onBack} className="mt-5 mb-3.5 -ms-2 text-xs text-muted-foreground">
      <ArrowLeft aria-hidden className="size-3.5 rtl:-scale-x-100" />
      {label}
    </Button>
  )
}

/** The provider owns installation. The person reviews each change here. */
export function ExtensionDetail({ cli, item, backLabel, onBack, onOpen, target, returnToAgent, chooser }: DetailProps) {
  const t = useMessages(extensionMessages)
  const core = useCoreWords()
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
        {chooser}
        {editor}
        <section role="alert" aria-label={t('extensionUnavailable')} className="space-y-3">
          <h2 className="text-sm font-medium">{t('extensionUnavailable')}</h2>
          <p className="text-xs text-muted-foreground">
            {t('couldNotRead')}
          </p>
          <ErrorLine error={detail.error} />
          <ChangeReview cli={cli} item={item} />
          <Button type="button" variant="outline" size="sm" disabled={detail.isFetching} onClick={() => { void detail.refetch() }}>
            {t('retry')}
          </Button>
        </section>
      </div>
    )
  }
  if (detail.data === undefined) {
    return (
      <div className="space-y-4">
        <BackButton label={backLabel} onBack={onBack} />
        <SkeletonContent label={t('loadingExtension')} layout="rows" />
      </div>
    )
  }

  const { item: shown, components, inventory, impact, profile_label } = detail.data
  const provider = cli === 'codex' ? 'Codex' : 'Claude Code'
  const skills = components.filter(component => component.kind === 'skill')
  const servers = components.filter(component => component.kind === 'mcp')
  const others = components.filter(component => component.kind === 'plugin')
  const facts: [string, string][] = [
    [t('factCli'), provider],
    [t('factSource'), shown.marketplace],
    ...(shown.version != null ? [[t('factVersion'), shown.version] as [string, string]] : []),
    [t('factScope'), t(SCOPE[shown.scope])],
    [t('factStatus'), shown.installed ? t('installed') : t('notInstalled')],
    [t('factAvailability'), t(STATUS[shown.availability])],
    [t('factProfile'), profile_label],
  ]

  return (
    <div className="space-y-[14px]">
      <BackButton label={backLabel} onBack={onBack} />
      <header className="!mt-0 flex flex-wrap items-center gap-[14px] border-b border-border pt-[3px] pb-[21px]">
        <ItemPicture kind={shown.kind} size="lg" />
        <div className="min-w-0 flex-1 basis-[150px]">
          <h2 dir="auto" className="break-words text-[19px] font-semibold">{shown.name}</h2>
          <p dir="auto" className="mt-1 text-xs text-muted-foreground">{shown.description}</p>
        </div>
        {shown.installed && (
          <span className="inline-flex items-center gap-[5px] text-xs text-success">
            <CircleCheck aria-hidden className="size-4" />
            {t('installed')}
          </span>
        )}
      </header>

      <section className="flex gap-3 rounded-xl border border-border bg-card px-4 py-[15px]">
        <Package aria-hidden className="mt-[3px] size-4 shrink-0 text-accent-line" />
        <div className="min-w-0 space-y-1">
          <p className="text-[13px] font-semibold">{provider} · {t(KIND[shown.kind])}</p>
          <p className="text-xs text-muted-foreground">
            {shown.parent_key != null ? t('includedWithPackage') : t('stayInProvider', { provider })}
          </p>
          {shown.parent_key != null && (
            <Button type="button" variant="outline" size="sm" onClick={() => onOpen(shown.parent_key!)}>
              {t('openPackage')}
            </Button>
          )}
        </div>
      </section>

      {chooser}
      {editor}
      {!target?.role && verified && (!target?.profile || target.profile === verified.profile_id) &&
        <ChangeReview key={detail.data.profile_id} cli={cli} item={item} detail={detail.data} />}

      <section className="flex gap-3 rounded-xl border border-border bg-card px-4 py-[15px]">
        <LockKeyhole aria-hidden className="mt-[3px] size-4 shrink-0 text-accent-line" />
        <div className="min-w-0 space-y-1">
          <p className="text-[13px] font-semibold">{t('managedBy', { provider })}</p>
          <p dir="auto" className="text-xs text-muted-foreground">{impact}</p>
        </div>
      </section>

      {/* Core's detail reason is the item's own, or else the access rule's, which the access controls show beside the rule. */}
      {shown.reason != null && <p dir="auto" role="status" className="text-xs text-muted-foreground">{core.why(shown.reason)}</p>}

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
          <section role="status" aria-label={t('inventoryUnavailable')} className="space-y-1">
            <h2 className="text-sm font-medium">{t('inventoryUnavailable')}</h2>
            <p className="text-xs text-muted-foreground">
              {t('inventoryUnavailableLine', { provider })}
            </p>
          </section>
        )
        : components.length === 0
          ? <p className="text-xs text-muted-foreground">{t('noComponents')}</p>
          : (
            <div className="space-y-5">
              <ComponentList title={t('includedSkills')} items={skills} onOpen={onOpen} />
              <ComponentList title={t('includedMcp')} items={servers} onOpen={onOpen} />
              <ComponentList title={t('includedPackages')} items={others} onOpen={onOpen} />
            </div>
          ))}
    </div>
  )
}
