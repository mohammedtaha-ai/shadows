// The project's identity shown as it looks: its colours, its type, and the directions to choose from.
import { tr } from '@/i18n'
import { Check, Moon, Sun } from 'lucide-react'
import { type CSSProperties, useState } from 'react'
import type { Identity, IdentityView } from '@/api/design'
import { Button } from '@/components/ui/button'
import { Nothing, Section } from '../home/section'

type Scheme = 'light' | 'dark'

const fonts = (...families: (string | null | undefined)[]) =>
  [...families.filter(family => family != null).map(family => `"${family.replaceAll('"', '')}"`), 'system-ui', 'sans-serif'].join(', ')

export function IdentityBoard({ view, busy, onApprove }: {
  view: IdentityView; busy: boolean; onApprove: (version: number) => void
}) {
  const [chosen, setChosen] = useState<number>()
  const [scheme, setScheme] = useState<Scheme>('light')
  const shown = view.versions.find(v => v.version === chosen) ?? view.current
  const versions = view.versions.slice(0, 8)
  const hasDark = shown != null && Object.keys(shown.content.dark ?? {}).length > 0
  return (
    <div id="identity" className="scroll-mt-4">
      <Section title={tr('design.identity')}>
        {shown == null
          ? <Nothing>{tr('design.noneYetAskTheDesignerForTwo')}</Nothing>
          : (
            <div className="overflow-hidden rounded-xl border border-border bg-card">
              <div className="flex flex-wrap items-center gap-2 border-b border-border px-3 py-2">
                <div className="flex max-w-full gap-1 overflow-x-auto rounded-lg bg-muted p-0.5">
                  {versions.map(version => (
                    <Button key={version.version} size="sm" variant="ghost" aria-pressed={version.version === shown.version}
                      className={version.version === shown.version ? 'bg-card shadow-sm hover:bg-card' : 'text-muted-foreground'}
                      onClick={() => setChosen(version.version)}>
                      <span dir="auto">{version.label || tr('design.version', { version: version.version })}</span>
                      {version.version === view.current?.version && version.approved_at != null && ` · ${tr('design.inUse')}`}
                    </Button>
                  ))}
                </div>
                <span className="flex-1" />
                {hasDark && (
                  <Button size="sm" variant="ghost" onClick={() => setScheme(scheme === 'light' ? 'dark' : 'light')}>
                    {scheme === 'light' ? <Moon aria-hidden /> : <Sun aria-hidden />}{scheme === 'light' ? tr('design.showDark') : tr('design.showLight')}
                  </Button>
                )}
                {(shown.approved_at == null || shown.version !== view.current?.version) && (
                  <Button size="sm" variant="outline" disabled={busy} onClick={() => onApprove(shown.version)}><Check aria-hidden />{tr('design.useThisIdentity')}</Button>
                )}
              </div>
              <Board identity={shown} scheme={hasDark ? scheme : 'light'} />
            </div>
          )}
      </Section>
    </div>
  )
}

function Board({ identity, scheme }: { identity: Identity; scheme: Scheme }) {
  const { content } = identity
  const colours: Record<string, string> = content[scheme] ?? {}
  const type = content.typography ?? {}
  const dark = scheme === 'dark'
  const colour = (role: string, fallback: string) => colours[role] ?? fallback
  const text = colour('text', dark ? '#eceef2' : '#17181c')
  const muted = colour('muted', dark ? '#a3a9b6' : '#5f6470')
  const radius = content.radius ?? 8
  const body = fonts(type.latin, type.arabic)
  const heading = fonts(type.heading, type.latin, type.arabic)
  const primary: CSSProperties = {
    background: colour('primary', '#2f5bd7'), color: colour('on_primary', '#ffffff'), borderRadius: radius,
  }
  const low = identity.contrast.filter(pair => pair.scheme === scheme)
  const line = `1px solid ${colour('border', '#c9ccd4')}`
  const arabic = fonts(type.arabic, type.latin)
  const facts = ([
    [tr('design.arabicFont'), type.arabic], [tr('design.latinFont'), type.latin], [tr('design.headingFont'), type.heading],
    [tr('design.textSize'), type.base_size == null ? undefined : `${type.base_size}px`],
    [tr('design.cornerRadius'), content.radius == null ? undefined : `${content.radius}px`],
    [tr('design.spacingUnit'), content.spacing == null ? undefined : `${content.spacing}px`],
    [tr('design.density'), content.density], [tr('design.components'), content.components],
  ] as const).filter(([, value]) => value != null)
  return (
    <div>
      <div className="grid gap-6 p-5 sm:p-8 md:grid-cols-[minmax(0,1fr)_minmax(0,20rem)]" style={{ background: colour('background', dark ? '#111318' : '#ffffff'), color: text, fontFamily: body }}>
        <div className="flex min-w-0 flex-col justify-center gap-4">
          <p aria-hidden className="flex items-baseline gap-5 text-6xl leading-none font-semibold" style={{ fontFamily: heading }}>
            <span style={{ color: colour('primary', '#2f5bd7') }}>{tr('design.aa')}</span>
            <span lang="ar" style={{ fontFamily: fonts(type.heading, type.arabic, type.latin) }}>أب</span>
          </p>
          <p className="text-3xl font-semibold text-start break-words" dir="auto" style={{ fontFamily: heading }}>{content.name}</p>
          {(content.voice ?? '') !== '' && <p className="max-w-prose text-sm text-start" dir="auto" style={{ color: muted }}>{content.voice}</p>}
        </div>
        <div className="space-y-3 p-4 shadow-lg" style={{ background: colour('surface', dark ? '#1a1d23' : '#f7f7f8'), borderRadius: radius * 1.5, border: line }}>
          <div dir="rtl" lang="ar" className="space-y-1">
            <p className="text-lg font-semibold" style={{ fontFamily: fonts(type.heading, type.arabic, type.latin) }}>بلاغ جديد من الموقع</p>
            <p className="text-sm" style={{ fontFamily: arabic, color: muted }}>أُرسل البلاغ رقم ١٢٤ وسيراجعه المشرف.</p>
          </div>
          <div aria-hidden className="px-3 py-2 text-sm" style={{ border: line, borderRadius: radius, color: muted }}>{tr('design.whereIsTheProblem')}</div>
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <span className="px-4 py-2 font-medium" style={primary}>{tr('design.sendReport')}</span>
            <span className="px-4 py-2" style={{ borderRadius: radius, border: line }}>{tr('design.cancel')}</span>
            {colours['accent'] !== undefined && <span aria-hidden className="ms-auto size-2.5 rounded-full" style={{ background: colours['accent'] }} />}
          </div>
        </div>
      </div>
      <div className="space-y-4 border-t border-border p-4">
        <ul aria-label={tr('design.colours', { scheme })} className="grid grid-cols-[repeat(auto-fill,minmax(6.5rem,1fr))] gap-3">
          {Object.entries(colours).map(([role, value]) => (
            <li key={role} className="text-xs">
              <span aria-hidden className="mb-1.5 block h-12 rounded-lg border border-border" style={{ background: value }} />
              <span className="block truncate font-medium capitalize">{role.replaceAll('_', ' ')}</span>
              <span className="font-mono text-2xs text-muted-foreground">{value}</span>
            </li>
          ))}
        </ul>
        {low.length > 0 && (
          <ul className="space-y-1 text-xs text-destructive-foreground">
            {low.map(pair => (
              <li key={`${pair.text}:${pair.background}`}>
                {tr('design.onIsHardToRead1Below', { pairText: pair.text.replaceAll('_', ' '), background: pair.background, ratio: pair.ratio })}
              </li>
            ))}
          </ul>
        )}
        {facts.length > 0 && (
          <dl className="grid grid-cols-2 gap-x-6 gap-y-2 border-t border-border/70 pt-4 text-xs sm:grid-cols-4">
            {facts.map(([term, value]) => (
              <div key={term}><dt className="text-muted-foreground">{term}</dt><dd dir="auto" className="font-medium">{value}</dd></div>
            ))}
          </dl>
        )}
        {(content.notes ?? '') !== '' && <p dir="auto" className="max-w-prose text-xs whitespace-pre-line">{content.notes}</p>}
        <p className="text-2xs text-faint-foreground">{tr('design.aFontShowsHereOnlyWhenIt')}</p>
      </div>
    </div>
  )
}
