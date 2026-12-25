// One job: the command that reads a file saved outside the person's folder.

import { useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { tasksMessages } from '../tasks-messages'

/** The command is one text, read left to right on any page, so what is copied is what runs. */
export function ReadSaved({ attemptId, className }: { attemptId: string; className?: string }) {
  const t = useMessages(tasksMessages)
  const command = `git show refs/shadows/saved/${attemptId}:./<path>`
  return (
    <p className={className}>
      {t('readSaved')} <code dir="ltr" className="break-all">{command}</code> <CopyButton text={command} size="icon-xs" />
    </p>
  )
}
