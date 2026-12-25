import { useQuery, useQueryClient } from '@tanstack/react-query'
import {
  designerExtensionsQuery,
  saveDesignerExtensionAnswer,
  setDesignerExtension,
} from '@/api/extensions'
import { designerInstructionsQuery } from '@/api/projects'
import { useOpenLibrary } from '@/app/navigation'
import { Button } from '@/components/ui/button'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useCoreWords } from '../core-words'
import { ErrorLine } from '../error-line'
import { SavingSwitch } from '../saving-switch'
import { InstructionFields, InstructionsPanel } from './instructions-editor'
import { Ltr, useMessages } from '@/i18n'
import { projectSettingsMessages } from './messages'

export function DesignerSettings({ projectId, instructionsOpen, onInstructions }: {
  projectId: string
  instructionsOpen: boolean
  onInstructions: (open: boolean) => void
}) {
  const client = useQueryClient()
  const t = useMessages(projectSettingsMessages)
  const openLibrary = useOpenLibrary()
  const core = useCoreWords()
  const instructions = useQuery(designerInstructionsQuery(projectId))
  const extensions = useQuery(designerExtensionsQuery(projectId))
  const lists = [
    { kind: 'skill', label: t('skills'), items: extensions.data?.skills ?? [] },
    { kind: 'mcp', label: t('mcpServers'), items: extensions.data?.mcp ?? [] },
  ] as const

  return (
    <section aria-label={t('codexDesigner')} className="space-y-3">
      <h2 className="text-sm font-medium">{t('codexDesigner')}</h2>
      <p className="text-xs text-muted-foreground">
        {t('codexChanges')}
      </p>
      {(instructions.isPending || extensions.isPending) && <SkeletonContent label={t('loadingDesigner')} />}
      {instructions.error && <ErrorLine error={instructions.error} onRetry={() => void instructions.refetch()} />}
      {instructions.data && (
        <InstructionsPanel open={instructionsOpen} onOpen={onInstructions}>
          <details className="surface-panel space-y-2 rounded-lg p-3 text-sm">
            <summary className="cursor-pointer">{t('builtInPrompt')}</summary>
            <p className="whitespace-pre-wrap text-xs text-muted-foreground">{instructions.data.base_prompt}</p>
          </details>
          {instructions.data.starter_skills.map(skill => (
            <details key={skill.name} className="surface-panel space-y-2 rounded-lg p-3 text-sm">
              <summary className="cursor-pointer"><bdi>{skill.name}</bdi> · <Ltr>{`v${skill.version}`}</Ltr></summary>
              <p className="whitespace-pre-wrap text-xs text-muted-foreground">{skill.body}</p>
            </details>
          ))}
          <InstructionFields projectId={projectId} saved={instructions.data.project ?? null} designer />
        </InstructionsPanel>
      )}
      {extensions.error && <ErrorLine error={extensions.error} onRetry={() => void extensions.refetch()} />}
      <h3 className="text-sm font-medium">{t('localLibrary')}</h3>
      {lists.filter(list => list.items.length > 0).map(({ kind, label, items }) => (
        <div key={kind} className="space-y-2">
          <h3 className="text-sm text-muted-foreground">{label}</h3>
          {items.map(item => (
            <SavingSwitch
              key={item.id}
              name={item.name}
              description={core.about(item)}
              enabled={item.enabled}
              request={{ project: projectId, kind, item: item.id }}
              send={(enabled, commandId) => setDesignerExtension(projectId, kind, item.id, enabled, commandId)}
              onSaved={saved => saveDesignerExtensionAnswer(client, projectId, kind, saved)}
            />
          ))}
        </div>
      ))}
      {extensions.data?.unsupported.map(item => (
        <p key={item.id} className="text-xs text-muted-foreground"><bdi>{item.name}</bdi> · <bdi>{item.reason}</bdi></p>
      ))}
      <Button type="button" variant="link" onClick={() => openLibrary()}>{t('addToDesignerLibrary')}</Button>
    </section>
  )
}
