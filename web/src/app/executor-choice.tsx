// One job: choosing a CLI, one model of its catalog and that model's effort. The task page and
// the settings of who runs on what draw the same three menus.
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
        <span>{label} CLI</span>
        <select aria-label={`${label} CLI`} className={SELECT} value={harness} disabled={pending || harnesses.data === undefined}
          onChange={(event) => onChange({ harness: event.target.value, model: '', effort: null })}>
          <option value="">Choose CLI</option>
          {harness !== '' && cli === undefined && <option value={harness} disabled>{harness}</option>}
          {choices.map(item => (
            <option key={item.kind} value={item.kind}
              disabled={!item.available || (item.kind === harness && unavailable)}>
              {item.label}{!item.available && item.reason ? ` · ${item.reason}` : ''}
            </option>
          ))}
        </select>
      </label>
      <label className="min-w-0 space-y-1 text-xs text-muted-foreground">
        <span>{label} model</span>
        <select aria-label={`${label} model`} className={SELECT} value={model} disabled={pending || catalog.data === undefined}
          onChange={(event) => onChange({ harness, model: event.target.value, effort: null })}>
          <option value="">{catalog.isFetching ? 'Loading models…' : 'Choose model'}</option>
          {model !== '' && selected === undefined && <option value={model} disabled>{plainModel(model)} · not offered now</option>}
          {modelGroups(models).map(group => (
            <optgroup key={group.provider ?? ''} label={group.provider ?? `Your ${cli?.label ?? harness} account`}>
              {group.models.map(item => <option key={item.id} value={item.id}>{item.label}</option>)}
            </optgroup>
          ))}
        </select>
      </label>
      {efforts.length > 0 && (
        <label className="min-w-0 space-y-1 text-xs text-muted-foreground">
          <span>{label} effort</span>
          <select aria-label={`${label} effort`} className={SELECT} value={effort ?? ''} disabled={pending}
            onChange={(event) => onChange({ harness, model, effort: event.target.value || null })}>
            <option value="">Choose effort</option>
            {effort !== null && !efforts.some(item => item.id === effort) &&
              <option disabled value={effort}>{effort}</option>}
            {efforts.map(item => <option key={item.id} value={item.id} disabled={!item.enabled}>
              {item.label}{!item.enabled && item.reason ? ` · ${item.reason}` : ''}
            </option>)}
          </select>
        </label>
      )}
    </div>
    {cli && !cli.available && cli.reason && <p className="text-xs text-muted-foreground">{cli.reason}</p>}
    {catalog.error && (unavailable ? <ErrorLine error={catalog.error} /> : (
      <div className="flex items-center gap-2 text-xs text-destructive-foreground">
        <span role="alert">Could not read {cli?.label ?? harness}'s models.</span>
        <Button type="button" size="sm" variant="outline" disabled={catalog.isFetching}
          onClick={() => { void catalog.refetch() }}>Retry</Button>
      </div>
    ))}
  </>
}
