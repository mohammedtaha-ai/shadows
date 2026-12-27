import { tr } from '@/i18n'
import { RoleModels } from '../../role-models'

export function RoleModelsSection() {
  return (
    <div className="space-y-4">
      <p className="text-sm text-muted-foreground">
        {tr('settings.whatANewConversationOrTaskStarts')}
      </p>
      <RoleModels projectId={null} />
    </div>
  )
}
