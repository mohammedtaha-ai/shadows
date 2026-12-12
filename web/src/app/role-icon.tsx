import type { RoleAppearance } from '@/api/conversation-roles'
import { cn } from 'cn'

const artwork = new Map([
  ['layers', { path: 'M12 2.5 22 8l-10 5.5L2 8l10-5.5ZM2 12.5 12 18l10-5.5M2 17l10 5.5L22 17', filled: false }],
  ['petals', { path: 'M12 10C9.6 8.4 8 6.9 8 5a4 4 0 0 1 8 0c0 1.9-1.6 3.4-4 5Zm2 2c1.6-2.4 3.1-4 5-4a4 4 0 1 1 0 8c-1.9 0-3.4-1.6-5-4Zm-2 2c2.4 1.6 4 3.1 4 5a4 4 0 0 1-8 0c0-1.9 1.6-3.4 4-5Zm-2-2c-1.6 2.4-3.1 4-5 4a4 4 0 0 1 0-8c1.9 0 3.4 1.6 5 4Z', filled: true }],
])
const fallback = 'M12 2.5 21 7.5v9l-9 5-9-5v-9l9-5Zm0 0 4.5 7.5L12 21.5 7.5 10 12 2.5ZM3 7.5 7.5 10h9L21 7.5'
const tones = new Map([
  ['violet', 'text-accent-line'],
  ['rose', 'text-rose-700 dark:text-rose-300'],
])

export function RoleIcon({ role, label, iconKey, tone, size = 16 }: RoleAppearance & { size?: 16 | 20 | 24 }) {
  const icon = iconKey === undefined ? undefined : artwork.get(iconKey)
  const color = icon !== undefined && tone !== undefined ? tones.get(tone) : undefined
  return (
    <svg viewBox="0 0 24 24" width={size} height={size}
      fill={icon?.filled ? 'currentColor' : 'none'} stroke={icon?.filled ? 'none' : 'currentColor'}
      strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" aria-label={label}
      focusable="false" data-agent-role={role} className={cn('shrink-0', color ?? 'text-muted-foreground')}>
      <path d={icon?.path ?? fallback} />
    </svg>
  )
}
