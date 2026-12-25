// One job: words written for a work's agent that it can no longer get, so that they are not lost.

import { type RefObject, useState } from 'react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { CopyButton } from '../copy-button'
import { workPlace, writeWords } from '../kept-words'
import { actionMessages } from './action-messages'
import { waitingWords } from './waiting-words'

export function UnsentWords({ workId, home }: { workId: string; home: RefObject<HTMLElement | null> }) {
  const t = useMessages(actionMessages)
  const [words, setWords] = useState(() => waitingWords(workId))
  if (words === '') return null
  return (
    <div className="max-w-2xl space-y-2 rounded-lg border border-border bg-card p-3 text-sm">
      <p className="text-muted-foreground">{t('unsent')}</p>
      <p dir="auto" className="whitespace-pre-wrap break-words">{words}</p>
      <div className="flex flex-wrap gap-2">
        <CopyButton text={words} size="sm" label={t('copyUnsent')} />
        <Button type="button" size="sm" variant="ghost" onClick={() => {
          writeWords(workPlace(workId), { text: '' })
          setWords('')
          home.current?.focus()
        }}>{t('dropUnsent')}</Button>
      </div>
    </div>
  )
}
