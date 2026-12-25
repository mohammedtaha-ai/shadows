import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { groupKeys, sendToGroup } from '@/api/groups'
import { ComposerFrame, ComposerInput, ComposerSendButton } from '@/app/conversation'
import { ErrorLine } from '../error-line'
import { useMessages } from '@/i18n'
import { groupsMessages } from './messages'
import { useDictation } from '@/app/voice'
import { MentionMenu, type Mentionable } from './mention-menu'
import { NoTalkHere } from './no-talk-here'

export function GroupComposer({ groupId, members }: { groupId: string; members: readonly Mentionable[] }) {
  const t = useMessages(groupsMessages)
  const client = useQueryClient()
  const [text, setText] = useState('')
  const [caret, setCaret] = useState(0)
  const [dismissed, setDismissed] = useState(false)
  const input = useRef<HTMLTextAreaElement>(null)
  const attempt = useRef<Attempt | null>(null)
  const locked = useRef(false)
  const send = useMutation({
    mutationFn: () => {
      attempt.current = attemptFor(attempt.current, { groupId, text })
      return sendToGroup(groupId, text, attempt.current.commandId)
    },
    onSuccess: () => {
      attempt.current = null
      setText('')
      setCaret(0)
      void client.invalidateQueries({ queryKey: groupKeys.list })
      void client.invalidateQueries({ queryKey: groupKeys.detail(groupId) })
      void client.invalidateQueries({ queryKey: groupKeys.messages(groupId) })
    },
    onSettled: () => { locked.current = false },
  })
  const mention = /(?:^|[^\p{L}\p{N}_@-])@([a-z0-9_-]*)$/iu.exec(text.slice(0, caret))
  const options = mention && !dismissed && !send.isPending
    ? members.filter(member => member.slug.startsWith(mention[1].toLowerCase()))
    : []

  // Spoken words land in the box; a group message is always sent by the person's own press.
  const dictation = useDictation(words => {
    setText(current => current.trim() === '' ? words : `${current.trimEnd()} ${words}`)
  }, { box: input, sends: false, disabled: send.isPending })

  function submit() {
    if (locked.current || text.trim() === '') return
    locked.current = true
    send.mutate()
  }

  function pick(slug: string) {
    if (!mention) return
    const start = caret - mention[1].length - 1
    const end = caret + (/^[a-z0-9_-]*/i.exec(text.slice(caret))?.[0].length ?? 0)
    const completed = `@${slug} `
    setText(text.slice(0, start) + completed + text.slice(end))
    setCaret(start + completed.length)
    requestAnimationFrame(() => {
      input.current?.focus()
      input.current?.setSelectionRange(start + completed.length, start + completed.length)
    })
  }

  return (
    <form onSubmit={event => { event.preventDefault(); submit() }}>
      <ComposerFrame>
        {dictation.strip}
        <ComposerInput input={{
          ref: input, 'aria-label': t('groupMessage'), placeholder: t('writePlaceholder'),
          value: text, readOnly: send.isPending,
          onChange: event => { setText(event.target.value); setCaret(event.target.selectionStart); setDismissed(false) },
          onSelect: event => setCaret(event.currentTarget.selectionStart),
          onKeyDown: event => {
            if (event.nativeEvent.isComposing) return
            if (event.key === 'Escape' && options.length > 0) { event.stopPropagation(); setDismissed(true) }
            if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); submit() }
          },
        }} overlay={options.length > 0 && (
          <div className="absolute inset-x-0 bottom-full z-10 mb-3">
            <MentionMenu members={options} onPick={pick} />
          </div>
        )} action={<>{dictation.button}{!dictation.active && <NoTalkHere />}<ComposerSendButton type="submit" label={t('sendMessage')} disabled={send.isPending || text.trim() === ''} /></>} />
        {send.error && <ErrorLine error={send.error} />}
      </ComposerFrame>
    </form>
  )
}
