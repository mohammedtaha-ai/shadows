// The project's identity shown as it looks: its colours, its type, and the directions to choose from.
import { type CSSProperties, useState } from 'react'
import type { Identity, IdentityView } from '@/api/design'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { designMessages } from '../design-messages'

type Scheme = 'light' | 'dark'

const fonts = (...families: (string | null | undefined)[]) =>
  [...families.filter(family => family != null).map(family => `"${family.replaceAll('"', '')}"`), 'system-ui', 'sans-serif'].join(', ')

export function IdentityBoard({ view, busy, onApprove }: {
  view: IdentityView; busy: boolean; onApprove: (version: number) => void
}) {
  const t = useMessages(designMessages)
  const [chosen, setChosen] = useState<number>()
  const [scheme, setScheme] = useState<Scheme>('light')
  const shown = view.versions.find(v => v.version === chosen) ?? view.current
  return (
    <section aria-labelledby="identity" className="space-y-3">
      <h2 id="identity" className="text-base font-semibold">{t('areaIdentity')}</h2>
      {shown == null
        ? <p className="text-sm text-muted-foreground">{t('noIdentity')}</p>
        : (
          <>
            <div className="flex flex-wrap items-center gap-2">
              {view.versions.slice(0, 8).map(version => (
                <Button key={version.version} size="sm" variant={version.version === shown.version ? 'secondary' : 'ghost'}
                  aria-pressed={version.version === shown.version} onClick={() => setChosen(version.version)}>
                  {version.label || t('identityVersion', { n: version.version })}
                  {version.version === view.current?.version && version.approved_at != null && ` · ${t('identityInUse')}`}
                </Button>
              ))}
              <span className="flex-1" />
              {Object.keys(shown.content.dark ?? {}).length > 0 && (
                <Button size="sm" variant="ghost" onClick={() => setScheme(scheme === 'light' ? 'dark' : 'light')}>
                  {scheme === 'light' ? t('showDark') : t('showLight')}
                </Button>
              )}
              {(shown.approved_at == null || shown.version !== view.current?.version) && (
                <Button size="sm" disabled={busy} onClick={() => onApprove(shown.version)}>{t('useIdentity')}</Button>
              )}
            </div>
            <Board identity={shown} scheme={Object.keys(shown.content.dark ?? {}).length > 0 ? scheme : 'light'} />
          </>
        )}
    </section>
  )
}

function Board({ identity, scheme }: { identity: Identity; scheme: Scheme }) {
  const t = useMessages(designMessages)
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
  return (
    <div className="overflow-hidden rounded-2xl border border-border">
      {/* A sample of the product in both its scripts, whatever language this app shows. */}
      <div dir="ltr" lang="en" className="grid gap-8 p-6 md:grid-cols-2" style={{ background: colour('background', dark ? '#111318' : '#ffffff'), color: text, fontFamily: body }}>
        <div className="space-y-3">
          <p className="text-3xl font-semibold" dir="auto" style={{ fontFamily: heading }}>{content.name}</p>
          {(content.voice ?? '') !== '' && <p className="max-w-prose text-sm" dir="auto" style={{ color: muted }}>{content.voice}</p>}
          <div className="flex flex-wrap items-center gap-3 pt-1 text-sm">
            <span className="px-4 py-2 font-medium" style={primary}>Send report</span>
            <span className="px-4 py-2" style={{ borderRadius: radius, border: `1px solid ${colour('border', '#c9ccd4')}` }}>Cancel</span>
          </div>
        </div>
        <div className="space-y-2 p-4" style={{ background: colour('surface', dark ? '#1a1d23' : '#f7f7f8'), borderRadius: radius * 1.5, border: `1px solid ${colour('border', '#c9ccd4')}` }}>
          <p dir="rtl" lang="ar" className="text-xl" style={{ fontFamily: fonts(type.heading, type.arabic, type.latin) }}>بلاغ جديد من الموقع</p>
          <p dir="rtl" lang="ar" className="text-sm" style={{ fontFamily: fonts(type.arabic, type.latin), color: muted }}>أُرسل البلاغ رقم ١٢٤ وسيراجعه المشرف.</p>
          <p className="pt-2 text-xl" style={{ fontFamily: heading }}>New field report</p>
          <p className="text-sm" style={{ color: muted }}>Report 124 was sent and waits for review.</p>
        </div>
      </div>
      <div className="space-y-4 border-t border-border p-4">
        <ul aria-label={t(dark ? 'darkColours' : 'lightColours')} className="flex flex-wrap gap-3">
          {Object.entries(colours).map(([role, value]) => (
            <li key={role} className="flex items-center gap-2 text-xs">
              <span aria-hidden className="size-7 rounded-lg border border-border" style={{ background: value }} />
              <span>{role.replaceAll('_', ' ')}<br /><span className="font-mono text-muted-foreground">{value}</span></span>
            </li>
          ))}
        </ul>
        {low.length > 0 && (
          <ul className="text-xs text-destructive-foreground">
            {low.map(pair => (
              <li key={`${pair.text}:${pair.background}`}>
                {t('lowContrast', { text: pair.text.replaceAll('_', ' '), background: pair.background, ratio: pair.ratio })}
              </li>
            ))}
          </ul>
        )}
        <dl className="grid gap-x-6 gap-y-1 text-xs sm:grid-cols-2 lg:grid-cols-3">
          {([
            ['arabicFont', type.arabic], ['latinFont', type.latin], ['headingFont', type.heading],
            ['textSize', type.base_size == null ? undefined : `${type.base_size}px`],
            ['cornerRadius', content.radius == null ? undefined : `${content.radius}px`],
            ['spacingUnit', content.spacing == null ? undefined : `${content.spacing}px`],
            ['density', content.density], ['components', content.components],
          ] as const).filter(([, value]) => value != null).map(([term, value]) => (
            <div key={term} className="flex gap-2"><dt className="text-muted-foreground">{t(term)}</dt><dd dir="auto">{value}</dd></div>
          ))}
        </dl>
        {(content.notes ?? '') !== '' && <p dir="auto" className="max-w-prose whitespace-pre-line text-xs">{content.notes}</p>}
        <p className="text-xs text-muted-foreground">{t('fontNote')}</p>
      </div>
    </div>
  )
}
