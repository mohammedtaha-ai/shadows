// A CLI, one model of its catalog and that model's effort: what a role or a task runs on.
import { useQuery } from '@tanstack/react-query'
import { catalogUnavailable, harnessCatalogQuery, harnessesQuery } from '@/api/harnesses'
import { plainModel } from '@/api/model-groups'

export interface RunsOn {
  harness: string
  model: string
  effort: string | null
}
export const NOTHING_CHOSEN: RunsOn = { harness: '', model: '', effort: null }

/** The catalog behind `value`, and whether `value` is complete and offered now. */
export function useRunsOn({ harness, model, effort }: RunsOn) {
  const harnesses = useQuery(harnessesQuery)
  const choices = harnesses.data?.filter(item => item.executor) ?? []
  const cli = choices.find(item => item.kind === harness)
  const catalog = useQuery({ ...harnessCatalogQuery(harness), enabled: cli?.available === true })
  const models = catalog.data?.models ?? []
  const selected = models.find(item => item.id === model)
  const efforts = selected?.efforts ?? []
  const unavailable = catalogUnavailable(catalog.error)
  const offered = !unavailable && cli?.available === true && selected !== undefined &&
    (efforts.length === 0 || efforts.some(item => item.enabled && item.id === effort))
  return { harnesses, choices, cli, catalog, models, selected, efforts, unavailable, offered }
}

/** "Claude Code · MiniMax-M3 (MiniMax) · high" */
export function runsOnText(value: RunsOn, state: Pick<ReturnType<typeof useRunsOn>, 'choices' | 'models'>): string {
  const model = state.models.find(item => item.id === value.model)
  const name = model?.provider != null ? `${model.label} (${model.provider})` : plainModel(value.model)
  return [state.choices.find(item => item.kind === value.harness)?.label ?? value.harness, name, value.effort]
    .filter(part => part !== null).join(' · ')
}
