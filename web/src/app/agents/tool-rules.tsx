import { SkeletonContent } from '@/components/ui/skeleton'
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef } from 'react'
import { Ban, Check, Hand } from 'lucide-react'
import { agentToolsQuery, saveToolRulesAnswer, setToolRules, type ToolRule, type ToolRuleEntry } from '@/api/extensions'
import { attemptFor, type Attempt } from '@/api/command-id'
import { Button } from '@/components/ui/button'
import { Ltr, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { agentsMessages } from './messages'

type Edit = (rules: ToolRuleEntry[]) => ToolRuleEntry[]

const choices = [
  { rule: 'allow', all: 'allowAll', one: 'allowTool', short: 'ruleAllow', Icon: Check },
  { rule: 'ask', all: 'askAll', one: 'askTool', short: 'ruleAsk', Icon: Hand },
  { rule: 'deny', all: 'blockAll', one: 'blockTool', short: 'ruleBlock', Icon: Ban },
] as const

export function ToolRules({ slug, id }: { slug: string; id: string }) {
  const t = useMessages(agentsMessages)
  const client = useQueryClient()
  const state = useQuery(agentToolsQuery(slug, id))
  const attempt = useRef<Attempt | null>(null)
  const locked = useRef(false)
  // A click that lands while a save is in flight is applied to the saved answer next.
  const queued = useRef<Edit[]>([])
  const toolsKey = agentToolsQuery(slug, id).queryKey
  const mutationKey = ['aylul-mcp-tool-rules', slug, id]
  const pending = useIsMutating({ mutationKey }) > 0
  const mutation = useMutation({ mutationKey, retry: false,
    mutationFn: (rules: ToolRuleEntry[]) => {
      attempt.current = attemptFor(attempt.current, { slug, id, rules })
      return setToolRules(slug, id, rules, attempt.current.commandId)
    },
    onSuccess: async saved => {
      attempt.current = null
      await saveToolRulesAnswer(client, slug, id, saved)
    },
    onError: () => { queued.current = [] },
    onSettled: () => {
      locked.current = false
      const next = queued.current
      queued.current = []
      if (next.length > 0) start(rules => next.reduce((current, edit) => edit(current), rules))
    },
  })
  const start = (edit: Edit) => {
    locked.current = true
    mutation.mutate(edit(client.getQueryData(toolsKey)?.rules ?? []))
  }
  const change = (edit: Edit) => {
    if (locked.current || pending) queued.current.push(edit)
    else start(edit)
  }
  if (state.isPending) return <SkeletonContent label={t('toolsLoading')} />
  if (state.error) return <div className="space-y-2"><ErrorLine error={state.error} /><Button type="button" variant="outline" disabled={state.isFetching} onClick={() => { void state.refetch() }}>{t('toolsRetry')}</Button></div>
  const { tools, rules, list_error: listError } = state.data
  const missing = rules.filter(rule => !tools.some(tool => tool.name === rule.tool))
  const setRule = (tool: string, rule: ToolRule) => change(current => [...current.filter(entry => entry.tool !== tool), { tool, rule }])
  return <div role="group" aria-label={t('toolPermissions')} className="space-y-3 border-t border-border pt-3">
    {listError && <p role="alert" className="text-sm text-destructive">{listError}</p>}
    {mutation.error && <ErrorLine error={mutation.error} />}
    {pending && <p role="status" className="text-xs text-muted-foreground">{t('saving')}</p>}
    {tools.length > 0 && <div role="group" aria-label={t('setAllGroup')} className="flex flex-wrap items-center gap-2">
      <span className="text-xs text-muted-foreground">{t('setAll')}</span>
      {choices.map(({ rule, all, short }) => <Button key={rule} type="button" size="xs" variant="outline" disabled={pending} aria-label={t(all)} onClick={() => change(current => [
        ...current.filter(entry => !tools.some(tool => tool.name === entry.tool)), ...tools.map(tool => ({ tool: tool.name, rule })),
      ])}>{t(short)}</Button>)}
    </div>}
    {tools.map(tool => {
      const current = rules.find(entry => entry.tool === tool.name)?.rule ?? 'ask'
      return <div key={tool.name} className="space-y-1">
        <div className="flex items-center justify-between gap-3">
          <span dir="ltr" className="min-w-0 break-words text-sm font-medium">{tool.name}</span>
          <div role="group" aria-label={t('permissionFor', { tool: tool.name })} className="flex shrink-0 gap-1">
            {choices.map(({ rule, one, Icon }) => <Button key={rule} type="button" size="icon-sm" variant={current === rule ? 'secondary' : 'ghost'} disabled={pending} aria-pressed={current === rule} title={t(one, { tool: tool.name })} onClick={() => setRule(tool.name, rule)}>
              <Icon aria-hidden="true" /><span className="sr-only">{t(one, { tool: tool.name })}</span>
            </Button>)}
          </div>
        </div>
        {tool.description && <p className="break-words text-xs text-muted-foreground">{tool.description}</p>}
      </div>
    })}
    {tools.length === 0 && !listError && <p className="text-xs text-muted-foreground">{t('noTools')}</p>}
    {missing.length > 0 && <div className="space-y-2">
      <p className="text-xs text-muted-foreground">{listError ? t('savedRules') : t('noLongerOffered')}</p>
      {missing.map(entry => <div key={entry.tool} className="flex items-center justify-between gap-2 text-xs">
        <Ltr><span className="min-w-0 break-words">{entry.tool} · {entry.rule}</span></Ltr>
        <Button type="button" size="xs" variant="outline" disabled={pending} aria-label={t('clearTool', { tool: entry.tool })} onClick={() => change(current => current.filter(rule => rule.tool !== entry.tool))}>{t('clear')}</Button>
      </div>)}
    </div>}
    {listError && <Button type="button" size="xs" variant="outline" disabled={pending || state.isFetching} onClick={() => { void state.refetch() }}>{t('toolsRetry')}</Button>}
  </div>
}
