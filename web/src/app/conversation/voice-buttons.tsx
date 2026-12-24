// One job: the message box's voice buttons, shown only where this device can do
// what they say.

import { cn } from 'cn'
import { Volume2, MicVocal } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { useReadAloud } from './speech'
import type { Dictation } from './use-dictation'

export function DictationButton({ dictation, disabled }: { dictation: Dictation; disabled: boolean }) {
  const t = useMessages(conversationMessages)
  if (!dictation.available) return null
  const label = dictation.listening ? t('stopDictation') : t('dictate')
  return (
    <Button variant="ghost" size="icon-sm" aria-label={label} title={label} aria-pressed={dictation.listening}
      disabled={disabled} onClick={dictation.toggle}
      className={cn(dictation.listening && 'bg-accent text-accent-line motion-safe:animate-pulse')}>
      <MicVocal aria-hidden className="size-4.5" />
    </Button>
  )
}

export function ReadAloudButton({ className }: { className?: string }) {
  const t = useMessages(conversationMessages)
  const { available, on, toggle } = useReadAloud()
  if (!available) return null
  const label = on ? t('stopReading') : t('readReplies')
  return (
    <Button variant="ghost" size="icon-sm" aria-label={label} title={label} aria-pressed={on} onClick={toggle}
      className={cn(on && 'bg-accent text-accent-line', className)}>
      <Volume2 aria-hidden className="size-4.5" />
    </Button>
  )
}
