// One job: what a structure is called and what it is for, in the reader's language.

import type { StructureName } from '@/api/structures'
import { useMessages } from '@/i18n'
import { structureMessages } from './messages'

const SHIPPED = ['full', 'small', 'laravel', 'react'] as const
type Shipped = (typeof SHIPPED)[number]
const shipped = (id: string): Shipped | undefined => SHIPPED.find(one => one === id)

/** One Shadows did not ship keeps the words it was written with. */
export function useStructureWords() {
  const t = useMessages(structureMessages)
  return {
    name: ({ id, name }: StructureName) => { const known = shipped(id); return known === undefined ? name : t(`${known}Name`) },
    about: ({ id, about }: { id: string; about: string }) => { const known = shipped(id); return known === undefined ? about : t(`${known}For`) },
  }
}
