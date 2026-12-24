// Shared display names of the backend-owned vision fields.
import type { VisionField } from '@/api/design'
import type { Say } from './waiting-item'
export const VISION_FIELDS: VisionField[] = ['purpose', 'users', 'goals', 'boundaries', 'technical_direction']
const LABELS = {
  purpose: 'fieldPurpose', users: 'fieldUsers', goals: 'fieldGoals', boundaries: 'fieldBoundaries',
  technical_direction: 'fieldTechnicalDirection',
} as const
const ITEMS = {
  purpose: 'itemPurpose', users: 'itemUsers', goals: 'itemGoals', boundaries: 'itemBoundaries',
  technical_direction: 'itemTechnicalDirection',
} as const
export const fieldLabel = (field: VisionField, t: Say) => t(LABELS[field])
/** The singular, lower-case name of one item of the field. */
export const itemLabel = (field: VisionField, t: Say) => t(ITEMS[field])
