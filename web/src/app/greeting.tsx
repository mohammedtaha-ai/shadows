// One job: the line that greets the person over a new session.

import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { personQuery } from '@/api/person'
import { useMessages } from '@/i18n'
import { sharedMessages } from './shared-messages'

/** Uses the name the person saved, and none when there is none. */
export function Greeting() {
  const t = useMessages(sharedMessages)
  const name = useQuery(personQuery).data?.name?.trim() ?? ''
  const [hour] = useState(() => new Date().getHours())
  const part = hour >= 5 && hour < 12 ? 'Morning' : hour >= 12 && hour < 18 ? 'Afternoon' : 'Evening'
  return (
    <p className="mx-auto max-w-lg text-center font-display text-[1.75rem]/11.25 text-balance text-foreground sm:text-[2.25rem]/11.25">
      {name === '' ? t(`good${part}`) : t(`good${part}Name`, { name })}
    </p>
  )
}
