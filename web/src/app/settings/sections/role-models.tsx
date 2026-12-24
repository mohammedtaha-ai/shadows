import { RoleModels } from '../../role-models'

export function RoleModelsSection() {
  return (
    <div className="space-y-4">
      <p className="text-sm text-muted-foreground">
        What a new conversation or task starts on. Running the executors on a saved provider leaves your account’s limit to the
        Planner. Each conversation and task can still choose its own, and a project can have its own choices in its settings.
      </p>
      <RoleModels projectId={null} />
    </div>
  )
}
