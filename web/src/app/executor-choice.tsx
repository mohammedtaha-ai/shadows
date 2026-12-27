// One job: choosing a CLI, one model of its catalog and that model's effort. The task page and
// the settings of who runs on what draw the same three menus.
import { said, tr } from '@/i18n'
import { cn } from 'cn'
import { modelGroups, plainModel } from '@/api/model-groups'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { ErrorLine } from './error-line'
import type { RunsOn, useRunsOn } from './runs-on'

const SELECT = cn(fieldClass, 'min-w-0 text-xs')

export function RunsOnFields({ label, value, state, pending, onChange }: {
  /** Whom this is for, before each menu's name: "Executor". */
  label: string
  value: RunsOn
  state: ReturnType<typeof useRunsOn>
  pending: boolean
  onChange: (next: RunsOn) => void
}) {
  const { harnesses, choices, cli, catalog, models, selected, efforts, unavailable } = state
  const { harness, model, effort } = value
  return <>
    <div className="grid gap-3">
      <label className="min-w-0 space-y-1 text-xs text-muted-foreground">
        <span>{tr('common.cli', { label })}</span>
        <select aria-label={tr('common.cli', { label })} className={SELECT} value={harness} disabled={pending || harnesses.data === undefined}
          onChange={(event) => onChange({ harness: event.target.value, model: '', effort: null })}>
          <option value="">{tr('common.chooseCli')}</option>
          {harness !== '' && cli === undefined && <option value={harness} disabled>{harness}</option>}
          {choices.map(item => (
            <option key={item.kind} value={item.kind}
              disabled={!item.available || (item.kind === harness && unavailable)}>
              {item.label}{!item.available && item.reason ? ` · ${said(item.reason)}` : ''}
            </option>
          ))}
        </select>
      </label>
      <label className="min-w-0 space-y-1 text-xs text-muted-foreground">
        <span>{tr('common.model', { label })}</span>
        <select aria-label={tr('common.model', { label })} className={SELECT} value={model} disabled={pending || catalog.data === undefined}
          onChange={(event) => onChange({ harness, model: event.target.value, effort: null })}>
          <option value="">{catalog.isFetching ? tr('common.loadingModels') : tr('common.chooseModel')}</option>
          {model !== '' && selected === undefined && <option value={model} disabled>{tr('common.notOfferedNow', { model: plainModel(model) })}</option>}
          {modelGroups(models).map(group => (
            <optgroup key={group.provider ?? ''} label={group.provider ?? tr('common.yourAccount', { cli: cli?.label ?? harness })}>
              {group.models.map(item => <option key={item.id} value={item.id}>{item.label}</option>)}
            </optgroup>
          ))}
        </select>
      </label>
      {efforts.length > 0 && (
        <label className="min-w-0 space-y-1 text-xs text-muted-foreground">
          <span>{tr('common.effort', { label })}</span>
          <select aria-label={tr('common.effort', { label })} className={SELECT} value={effort ?? ''} disabled={pending}
            onChange={(event) => onChange({ harness, model, effort: event.target.value || null })}>
            <option value="">{tr('common.chooseEffort')}</option>
            {effort !== null && !efforts.some(item => item.id === effort) &&
              <option disabled value={effort}>{effort}</option>}
            {efforts.map(item => <option key={item.id} value={item.id} disabled={!item.enabled}>
              {item.label}{!item.enabled && item.reason ? ` · ${said(item.reason)}` : ''}
            </option>)}
          </select>
        </label>
      )}
    </div>
    {cli && !cli.available && cli.reason && <p className="text-xs text-muted-foreground">{said(cli.reason)}</p>}
    {catalog.error && (unavailable ? <ErrorLine error={catalog.error} /> : (
      <div className="flex items-center gap-2 text-xs text-destructive-foreground">
        <span role="alert">{tr('common.couldNotReadSModels', { cli: cli?.label ?? harness })}</span>
        <Button type="button" size="sm" variant="outline" disabled={catalog.isFetching}
          onClick={() => { void catalog.refetch() }}>{tr('common.retry')}</Button>
      </div>
    ))}
  </>
}
