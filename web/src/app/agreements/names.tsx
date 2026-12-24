// Names for the stable ids an agreement stores: a part, and who wrote a version.
import { useQuery } from '@tanstack/react-query'
import type { AgreementVersion } from '@/api/agreements'
import { partQuery } from '@/api/design'
import { threadQuery } from '@/api/threads'
import { SkeletonText } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { agreementsMessages } from './messages'

export function PartName({ projectId, id }: { projectId: string; id: string }) {
  const part = useQuery(partQuery(projectId, id))
  const t = useMessages(agreementsMessages)
  return <>{part.data?.part.content.title ?? (part.isError ? t('partUnavailable') : <SkeletonText label={t('partLoading')} />)}</>
}

export function WriterName({ writer }: { writer: AgreementVersion['writer'] }) {
  const t = useMessages(agreementsMessages)
  if (writer.kind === 'Thread') return <ThreadName id={writer.id} />
  if (writer.kind === 'Grant') return <>{t('writerExternal')}</>
  return <>{t('writerYou')}</>
}

function ThreadName({ id }: { id: string }) {
  const thread = useQuery(threadQuery(id))
  const t = useMessages(agreementsMessages)
  return <>{thread.data?.title ?? (thread.isError ? t('writerConversation') : <SkeletonText label={t('conversationLoading')} />)}</>
}
