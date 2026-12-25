// One job: one line that says which structure a proposed map was written for, with the way to choose another.

import { Link } from '@tanstack/react-router'
import type { MapProposal } from '@/api/design'
import { structureOf } from '@/api/structures'
import { useMessages } from '@/i18n'
import { structureMessages } from './messages'
import { useStructureWords } from './structure-words'

export function FollowsStructure({ projectId, proposal }: { projectId: string; proposal: MapProposal }) {
  const t = useMessages(structureMessages)
  const words = useStructureWords()
  const structure = structureOf(proposal)
  if (structure === null) return null
  return (
    <p className="text-sm text-muted-foreground">
      {t('follows')}{' '}
      <Link to="/projects/$projectId/settings" params={{ projectId }} search={{ section: 'structure' }}
        className="rounded-sm text-foreground underline underline-offset-2 outline-none hover:no-underline focus-visible:ring-2 focus-visible:ring-ring"><bdi>{words.name(structure)}</bdi></Link>
    </p>
  )
}
