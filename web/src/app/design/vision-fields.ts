// Shared display names of the backend-owned vision fields.
import { tr } from '@/i18n'
import type { VisionField } from '@/api/design'
export const VISION_FIELDS: VisionField[] = ['purpose', 'users', 'goals', 'boundaries', 'technical_direction']
const LABELS: Record<VisionField, string> = {
  purpose: tr('design.purpose'), users: tr('design.users'), goals: tr('design.goals'), boundaries: tr('design.boundaries'), technical_direction: tr('design.technicalDirection'),
}
export const fieldLabel = (field: VisionField) => LABELS[field]
