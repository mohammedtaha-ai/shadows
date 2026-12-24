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
import { ErrorLine } from '../error-line'
import { SavingSwitch } from '../saving-switch'
import { InstructionFields, InstructionsPanel } from './instructions-editor'

export function DesignerSettings({ projectId, instructionsOpen, onInstructions }: {
  projectId: string
  instructionsOpen: boolean
  onInstructions: (open: boolean) => void
}) {
  const client = useQueryClient()
  const openLibrary = useOpenLibrary()
  const instructions = useQuery(designerInstructionsQuery(projectId))
  const extensions = useQuery(designerExtensionsQuery(projectId))
  const lists = [
    { kind: 'skill', label: 'Skills', items: extensions.data?.skills ?? [] },
    { kind: 'mcp', label: 'MCP servers', items: extensions.data?.mcp ?? [] },
  ] as const

  return (
    <section aria-label="UI/UX designer" className="space-y-3">
      <h2 className="text-sm font-medium">UI/UX designer</h2>
      <p className="text-xs text-muted-foreground">
        Instructions reach every designer the next time a design session opens. The library below reaches Codex; Claude Code brings its own skills and servers.
      </p>
      {(instructions.isPending || extensions.isPending) && <SkeletonContent label="Loading designer settings…" />}
      {instructions.error && <ErrorLine error={instructions.error} />}
      {instructions.data && (
        <InstructionsPanel open={instructionsOpen} onOpen={onInstructions}>
          <details className="surface-panel space-y-2 rounded-lg p-3 text-sm">
            <summary className="cursor-pointer">Built-in design prompt</summary>
            <p className="whitespace-pre-wrap text-xs text-muted-foreground">{instructions.data.base_prompt}</p>
          </details>
          {instructions.data.starter_skills.map(skill => (
            <details key={skill.name} className="surface-panel space-y-2 rounded-lg p-3 text-sm">
              <summary className="cursor-pointer">{skill.name} · v{skill.version}</summary>
              <p className="whitespace-pre-wrap text-xs text-muted-foreground">{skill.body}</p>
            </details>
          ))}
          <InstructionFields projectId={projectId} saved={instructions.data.project ?? null} designer />
        </InstructionsPanel>
      )}
      {extensions.error && <ErrorLine error={extensions.error} />}
      <h3 className="text-sm font-medium">Local library</h3>
      {lists.filter(list => list.items.length > 0).map(({ kind, label, items }) => (
        <div key={kind} className="space-y-2">
          <h3 className="text-sm text-muted-foreground">{label}</h3>
          {items.map(item => (
            <SavingSwitch
              key={item.id}
              name={item.name}
              description={item.description}
              enabled={item.enabled}
              request={{ project: projectId, kind, item: item.id }}
              send={(enabled, commandId) => setDesignerExtension(projectId, kind, item.id, enabled, commandId)}
              onSaved={saved => saveDesignerExtensionAnswer(client, projectId, kind, saved)}
            />
          ))}
        </div>
      ))}
      {extensions.data?.unsupported.map(item => (
        <p key={item.id} className="text-xs text-muted-foreground">{item.name} · {item.reason}</p>
      ))}
      <Button type="button" variant="link" onClick={() => openLibrary()}>Add to designer library</Button>
    </section>
  )
}
