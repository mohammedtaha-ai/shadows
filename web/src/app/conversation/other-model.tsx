// One job: leaving a service that does not open any more. A conversation on a provider that was
// removed or lost its key has no session, so its models come from the CLI's catalog.
import { tr } from '@/i18n'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { harnessCatalogQuery } from '@/api/harnesses'
import { modelGroups } from '@/api/model-groups'
import { changeModel, saveSessionAnswer } from '@/api/sessions'
import { fieldClass } from '@/components/ui/input'
import { cn } from 'cn'
import { ErrorLine } from '../error-line'

export function OtherModel({ threadId, harness, account }: { threadId: string; harness: string; account: string }) {
  const client = useQueryClient()
  const catalog = useQuery(harnessCatalogQuery(harness))
  const move = useMutation({
    mutationFn: (model: string) => changeModel(threadId, model),
    onSuccess: answer => saveSessionAnswer(client, threadId, answer),
  })
  if (!catalog.data?.models.length) return null
  return <>
    <select aria-label={tr('conversation.chooseAnotherModel')} className={cn(fieldClass, 'w-auto text-xs')} value="" disabled={move.isPending}
      onChange={event => move.mutate(event.target.value)}>
      <option value="">{move.isPending ? tr('conversation.moving') : tr('conversation.chooseAnotherModel')}</option>
      {modelGroups(catalog.data.models).map(group => (
        <optgroup key={group.provider ?? ''} label={group.provider ?? account}>
          {group.models.map(model => <option key={model.id} value={model.id}>{model.label}</option>)}
        </optgroup>
      ))}
    </select>
    {move.error && <ErrorLine error={move.error} />}
  </>
}
