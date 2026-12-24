import { Link } from '@tanstack/react-router'
import type { components } from '@/api/schema'
import { useMessages } from '@/i18n'
import { tasksMessages } from '../tasks-messages'

type MockupPin = components['schemas']['MockupPin']

export function MockupReferences({ projectId, pins }: { projectId: string; pins?: readonly MockupPin[] }) {
  const t = useMessages(tasksMessages)
  if (!pins?.length) return null
  return (
    <section aria-label={t('mockupsApproved')} className="mb-4 space-y-1">
      <h3 className="text-sm font-semibold">{t('mockupsApproved')}</h3>
      <ul className="space-y-1 text-xs">
        {pins.map(pin => (
          <li key={`${pin.mockup_id}:${pin.revision}`} className="flex flex-wrap items-center gap-2">
            <Link className="text-primary underline" to="/projects/$projectId/state" params={{ projectId }}
              search={{ view: 'mockups', element: pin.screen_id, mockup_id: pin.mockup_id, revision: pin.revision }}>
              {t('mockupDesign', { screen: pin.screen_id, revision: pin.revision })}
            </Link>
            {!!pin.regions?.length && <span className="text-muted-foreground">{pin.regions.join(', ')}</span>}
          </li>
        ))}
      </ul>
    </section>
  )
}
