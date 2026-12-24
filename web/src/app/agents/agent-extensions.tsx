import { SkeletonContent } from '@/components/ui/skeleton'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { agentExtensionsQuery, setAgentExtension, saveAgentExtensionAnswer } from '@/api/extensions'
import { Button } from '@/components/ui/button'
import { ErrorLine } from '../error-line'
import { SavingSwitch } from '../saving-switch'
import { useOpenLibrary } from '@/app/navigation'
import { useMessages } from '@/i18n'
import { agentsMessages } from './messages'
import { ToolRules } from './tool-rules'

export function AgentExtensions({ slug }: { slug: string }) {
  const t = useMessages(agentsMessages)
  const state = useQuery(agentExtensionsQuery(slug))
  const openLibrary = useOpenLibrary()
  const client = useQueryClient()
  return (
    <section role="group" aria-label={t('capabilities')} className="space-y-3">
      <h2 className="font-medium">{t('capabilities')}</h2>
      {state.isPending ? (
        <SkeletonContent label={t('capabilitiesLoading')} />
      ) : state.error ? (
        <div className="space-y-3">
          <ErrorLine error={state.error} />
          <Button
            type="button"
            variant="outline"
            disabled={state.isFetching}
            onClick={() => { void state.refetch() }}
          >
            {t('capabilitiesRetry')}
          </Button>
        </div>
      ) : state.data.plugins.length + state.data.skills.length + state.data.mcp.length === 0 ? (
        <p>{t('capabilitiesNone')}</p>
      ) : (
        <>
          <p className="text-xs text-muted-foreground">{t('capabilitiesNext')}</p>
          {(['skill', 'plugin', 'mcp'] as const).map(kind => (
            <div key={kind} className="space-y-3">
              <h3 className="text-sm text-muted-foreground">
                {kind === 'skill' ? t('kindSkills') : kind === 'plugin' ? t('kindPlugins') : t('kindMcp')}
              </h3>
              {(kind === 'plugin' ? state.data.plugins : kind === 'skill' ? state.data.skills : state.data.mcp).map(item => (
                <SavingSwitch
                  key={`${slug}:${kind}:${item.id}`}
                  name={item.name}
                  description={item.description}
                  enabled={item.enabled}
                  request={{ slug, kind, id: item.id }}
                  send={(enabled, commandId) => setAgentExtension(slug, kind, item.id, enabled, commandId)}
                  onSaved={async saved => {
                    await saveAgentExtensionAnswer(client, slug, kind, saved)
                    await client.invalidateQueries({ queryKey: agentExtensionsQuery(slug).queryKey, exact: true })
                  }}
                >
                  {kind === 'mcp' && item.enabled && <ToolRules slug={slug} id={item.id} />}
                </SavingSwitch>
              ))}
            </div>
          ))}
        </>
      )}
      <Button type="button" variant="link" onClick={() => openLibrary()}>{t('addToLibrary')}</Button>
    </section>
  )
}
