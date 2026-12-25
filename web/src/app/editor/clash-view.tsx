// One job: the choice between the text on the disk and the person's, when both changed.
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { TextChanges } from './file-changes'
import { editorMessages } from './messages'
import type { Clash } from './use-project-file'

export const CLASH_WORDS = { changed: 'changedOnDisk', gone: 'goneOnDisk', other: 'otherOnDisk' } as const satisfies Record<Clash['kind'], string>

export function ClashView({ path, clash, mine, saving, onGoOn, onTake, onPut }: {
  path: string
  clash: Clash
  mine: string
  saving: boolean
  onGoOn: () => void
  onTake: () => void
  onPut: () => void
}) {
  const t = useMessages(editorMessages)
  return (
    <div className="min-h-0 flex-1 space-y-4 overflow-y-auto p-3">
      <p className="text-sm">{t(CLASH_WORDS[clash.kind])}</p>
      <div className="flex flex-wrap gap-2">
        <Button size="sm" onClick={onGoOn}>{t('goOn')}</Button>
        {clash.kind !== 'other' && <Button size="sm" variant="outline" disabled={saving} onClick={onPut}>
          {saving ? t('saving') : t(clash.kind === 'gone' ? 'makeAgain' : 'putMine')}
        </Button>}
        <Button size="sm" variant="outline" disabled={saving} onClick={onTake}>{t(clash.kind === 'changed' ? 'takeTheirs' : 'letGo')}</Button>
      </div>
      {clash.kind === 'changed' && <section aria-label={t('apart')} className="space-y-2">
        <h3 className="flex flex-wrap items-baseline gap-x-3 text-xs font-semibold text-muted-foreground">
          {t('apart')}
          <span className="font-normal"><Ltr><b className="font-mono text-destructive-foreground">−</b></Ltr> {t('legendThere')}</span>
          <span className="font-normal"><Ltr><b className="font-mono text-success">+</b></Ltr> {t('legendMine')}</span>
        </h3>
        <TextChanges path={path} before={clash.text} after={mine} />
      </section>}
      {clash.kind === 'changed' && <WholeText title={t('wholeThere')} text={clash.text} />}
      <WholeText title={t('wholeMine')} text={mine} copy={t('copyMine')} />
    </div>
  )
}

/** Drawn only once it is opened: a text can be long. */
function WholeText({ title, text, copy }: { title: string; text: string; copy?: string }) {
  const [open, setOpen] = useState(false)
  return (
    <div className="flex items-start gap-1">
      <details onToggle={event => setOpen(event.currentTarget.open)} className="min-w-0 flex-1 text-xs">
        <summary className="cursor-pointer rounded-sm py-1 font-medium outline-none focus-visible:ring-2 focus-visible:ring-ring">{title}</summary>
        {open && <pre dir="ltr" tabIndex={0} className="mt-1 max-h-80 overflow-auto rounded-lg border border-border bg-background p-3 font-mono leading-5">{text}</pre>}
      </details>
      {copy !== undefined && <CopyButton text={text} size="icon-xs" label={copy} />}
    </div>
  )
}
