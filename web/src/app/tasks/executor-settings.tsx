import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { catalogUnavailable, harnessCatalogQuery, harnessesQuery } from '@/api/harnesses'
import type { ExecutorChoice, ExecutorInput } from '@/api/runs'
import { cn } from 'cn'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { useMessages } from '@/i18n'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { ReadLine } from '../read-line'
import { tasksMessages } from '../tasks-messages'
import { useSettingNames } from '@/app/setting-names'

const SELECT = cn(fieldClass, 'min-w-0 text-xs')
const CHOSEN_BY = {
  person: 'chosenPerson',
  planner: 'chosenPlanner',
  external: 'chosenExternal',
} as const satisfies Record<ExecutorChoice['chosen_by'], string>
const EMPTY: ExecutorInput ={ harness: '', model: '', effort: null }

export function ExecutorSettings({ saved, pending, error, save }: {
  saved: ExecutorChoice | null
  pending: boolean
  error: Error | null
  save: (input: ExecutorInput) => Promise<ExecutorChoice>
}) {
  const names = useSettingNames()
  const core = useCoreWords()
  const t = useMessages(tasksMessages)
  const [edits, setEdits] = useState<ExecutorInput | null>(null)
  const selection = edits ?? saved ?? EMPTY
  const { harness, model, effort } = selection
  const harnesses = useQuery(harnessesQuery)
  const choices = harnesses.data?.filter(item => item.executor) ?? []
  const cli = choices.find(item => item.kind === harness)
  const catalog = useQuery({ ...harnessCatalogQuery(harness), enabled: cli?.available === true })
  const models = catalog.data?.models ?? []
  const selected = models.find(item => item.id === model)
  const efforts = selected?.efforts ?? []
  const unavailable = catalogUnavailable(catalog.error)
  const changed = saved === null || saved.harness !== harness || saved.model !== model || saved.effort !== effort
  const canSave = changed && !unavailable && cli?.available === true && selected !== undefined &&
    (efforts.length === 0 || efforts.some(item => item.enabled && item.id === effort))

  return (
    <section aria-label={t('execSettings')} className="space-y-3">
      <h3 className="text-sm font-semibold">{t('execHeading')}</h3>
      {saved === null ? <p className="text-xs text-muted-foreground">{t('execNone')}</p> : (
        <p className="break-words text-xs text-muted-foreground">
          {t('execSaved', { cli: choices.find(item => item.kind === saved.harness)?.label ?? saved.harness, model: saved.model })}
          {saved.effort === null ? '' : ` · ${names.name('effort', saved.effort)}`}{t('execChosenBy', { who: t(CHOSEN_BY[saved.chosen_by]) })}
        </p>
      )}
      <ReadLine read={harnesses} />
      <form className="space-y-3" onSubmit={(event) => {
        event.preventDefault()
        if (!canSave || pending) return
        void save({ harness, model, effort: efforts.length === 0 ? null : effort }).then(
          () => setEdits(null), () => {},
        )
      }}>
        <div className="grid gap-3">
          <label className="min-w-0 space-y-1 text-xs text-muted-foreground">
            <span>{t('execCli')}</span>
            <select aria-label={t('execCli')} className={SELECT} value={harness} disabled={pending || harnesses.data === undefined}
              onChange={(event) => setEdits({ harness: event.target.value, model: '', effort: null })}>
              <option value="">{t('chooseCli')}</option>
              {harness !== '' && cli === undefined && <option value={harness} disabled>{harness}</option>}
              {choices.map(item => (
                <option key={item.kind} value={item.kind}
                  disabled={!item.available || (item.kind === harness && unavailable)}>
                  {item.label}{!item.available && item.reason ? ` · ${core.why(item.reason)}` : ''}
                </option>
              ))}
            </select>
          </label>
          <label className="min-w-0 space-y-1 text-xs text-muted-foreground">
            <span>{t('execModel')}</span>
            <select aria-label={t('execModel')} className={SELECT} value={model} disabled={pending || catalog.data === undefined}
              onChange={(event) => setEdits({ harness, model: event.target.value, effort: null })}>
              <option value="">{catalog.isFetching ? t('loadingModels') : t('chooseModel')}</option>
              {model !== '' && selected === undefined && <option value={model} disabled>{model}</option>}
              {models.map(item => <option key={item.id} value={item.id}>{item.label}</option>)}
            </select>
          </label>
          {efforts.length > 0 && (
            <label className="min-w-0 space-y-1 text-xs text-muted-foreground">
              <span>{t('execEffort')}</span>
              <select aria-label={t('execEffort')} className={SELECT} value={effort ?? ''} disabled={pending}
                onChange={(event) => setEdits({ harness, model, effort: event.target.value || null })}>
                <option value="">{t('chooseEffort')}</option>
                {effort !== null && !efforts.some(item => item.id === effort) &&
                  <option disabled value={effort}>{names.name('effort', effort)}</option>}
                {names.named('effort', efforts).map(item => <option key={item.id} value={item.id} disabled={!item.enabled}>
                  {item.label}{!item.enabled && item.reason ? ` · ${core.why(item.reason)}` : ''}
                </option>)}
              </select>
            </label>
          )}
        </div>
        {cli && !cli.available && cli.reason && <p className="text-xs text-muted-foreground">{core.why(cli.reason)}</p>}
        {catalog.error && (unavailable ? <ErrorLine error={catalog.error} /> : (
          <div className="flex items-center gap-2 text-xs text-destructive-foreground">
            <span role="alert">{t('couldNotRead', { cli: cli?.label ?? harness })}</span>
            <Button type="button" size="sm" variant="outline" disabled={catalog.isFetching}
              onClick={() => { void catalog.refetch() }}>{t('retry')}</Button>
          </div>
        ))}
        <Button type="submit" size="sm" disabled={!canSave || pending}>{pending ? t('saving') : t('saveExecutor')}</Button>
        {error && <ErrorLine error={error} />}
      </form>
    </section>
  )
}
