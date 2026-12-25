// One job: choosing the structure a project follows, with what each would not fit said before it is chosen.

import { useId, useRef, useState } from 'react'
import type { ProjectStructure, StructureOption } from '@/api/structures'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { structureMessages } from './messages'
import { MisfitList } from './misfit-list'
import { useStructureWords } from './structure-words'
import { useStructureChange } from './use-structure-change'

export function StructureChoice({ projectId, used, options }: { projectId: string; used: ProjectStructure; options: readonly StructureOption[] }) {
  const t = useMessages(structureMessages)
  const words = useStructureWords()
  const group = useRef<HTMLFieldSetElement>(null)
  const name = useId()
  // Looking at one chooses nothing: the arrow keys move between them, and a button saves.
  const [picked, setPicked] = useState<string | null>(null)
  // Most visits only read what is in use, so the others wait behind one button.
  const [all, setAll] = useState(false)
  // Each button here goes away once it is pressed.
  const toChecked = () => group.current?.querySelector<HTMLInputElement>('input:checked')?.focus()
  const change = useStructureChange(projectId, () => {
    toChecked()
    setPicked(null)
  })
  const shown = picked ?? used.structure.id
  const pick = (id: string) => {
    if (change.isPending) return
    change.reset()
    setPicked(id === used.structure.id ? null : id)
  }
  return (
    <fieldset ref={group} aria-busy={change.isPending} className="space-y-1.5">
      <legend className="mb-1 text-sm font-semibold">{t('title')}</legend>
      <p className="mb-3 text-xs text-muted-foreground">{t('about')}</p>
      {options.filter(option => all || option.id === used.structure.id).map(option => {
        const inUse = option.id === used.structure.id
        const ids = { name: `${name}-${option.id}`, about: `${name}-${option.id}-about` }
        return (
          <div key={option.id} data-structure={option.id} className="rounded-lg border border-border bg-card has-checked:border-foreground/40">
            <label className="flex items-start gap-2 p-3 text-sm">
              <input type="radio" name={name} className="mt-1" checked={shown === option.id} onChange={() => pick(option.id)}
                aria-labelledby={ids.name} aria-describedby={ids.about} />
              <span className="min-w-0 flex-1 space-y-0.5">
                <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
                  <bdi id={ids.name} className="font-medium">{words.name(option)}</bdi>
                  {inUse && <span className="rounded-full bg-muted px-2 py-0.5 text-2xs font-medium text-muted-foreground">{t('inUse', { n: used.number })}</span>}
                </span>
                <span id={ids.about} className="block text-xs text-muted-foreground">
                  <span dir="auto" className="block">{words.about(option)}</span>
                  <span className="block">{t('parts')} <Ltr>{option.parts.join(', ')}</Ltr></span>
                  {!inUse && shown !== option.id && option.does_not_fit.length > 0
                    && <span className="block">{t('wouldNotFit', { n: option.does_not_fit.length })}</span>}
                </span>
              </span>
            </label>
            {inUse && <InUse used={used} pending={change.isPending} onMove={number => change.mutate({ kind: 'choose', id: option.id, number })} />}
            {!inUse && shown === option.id && <div className="space-y-2.5 px-3 pb-3 ps-8">
              {option.does_not_fit.length === 0 ? <p className="text-xs text-muted-foreground">{t('fits')}</p>
                : <MisfitList label={t('ifChosen')} misfits={option.does_not_fit} />}
              <Button type="button" size="sm" disabled={change.isPending} onClick={() => change.mutate({ kind: 'choose', id: option.id, number: option.number })}>
                {change.isPending ? t('saving') : t('use', { name: words.name(option) })}</Button>
            </div>}
          </div>
        )
      })}
      {!all && options.length > 1 && <Button type="button" size="sm" variant="outline" onClick={() => { toChecked(); setAll(true) }}>{t('others')}</Button>}
      <p role="status" className="text-xs text-muted-foreground empty:hidden">{change.isSuccess && t('chosen')}</p>
      {change.error !== null && <ErrorLine error={change.error} />}
    </fieldset>
  )
}

function InUse({ used, pending, onMove }: {
  used: ProjectStructure
  pending: boolean
  onMove: (number: number) => void
}) {
  const t = useMessages(structureMessages)
  const { newer } = used
  if (newer === null && used.does_not_fit.length === 0) return null
  return (
    <div className="space-y-2.5 px-3 pb-3 ps-8">
      <MisfitList label={t('doesNotFit')} misfits={used.does_not_fit} />
      {newer !== null && <div className="space-y-2 text-xs">
        <p>{t('newer', { n: newer.number, used: used.number })}</p>
        <ul className="list-disc space-y-0.5 ps-4 text-muted-foreground">{newer.changes.map((text, index) => <li key={index} dir="auto">{text}</li>)}</ul>
        <Button type="button" size="sm" variant="outline" disabled={pending} onClick={() => onMove(newer.number)}>{t('move', { n: newer.number })}</Button>
      </div>}
    </div>
  )
}
