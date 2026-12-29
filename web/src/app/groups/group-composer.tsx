import { tr } from '@/i18n'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { attemptFor, type Attempt } from '@/api/command-id'
import { groupKeys, sendToGroup } from '@/api/groups'
import { ComposerFrame, ComposerInput, ComposerSendButton } from '@/app/conversation'
import { ErrorLine } from '../error-line'
import { QuoteChips, useQuotes, withQuotes } from '@/app/quote'
import { inGroup, useUnsent } from '@/app/unsent'
import { useDictation } from '@/app/voice'
import { MentionMenu, type Mentionable } from './mention-menu'

export function GroupComposer({ groupId, members }: { groupId: string; members: readonly Mentionable[] }) {
  const client = useQueryClient()
  const [text, setText] = useUnsent(inGroup(groupId), 'text')
  const [caret, setCaret] = useState(0)
  const [dismissed, setDismissed] = useState(false)
  const input = useRef<HTMLTextAreaElement>(null)
  const attempt = useRef<Attempt | null>(null)
  const locked = useRef(false)
  const { quotes, remove } = useQuotes()
  const send = useMutation({
    mutationFn: async () => {
      // A name inside quoted words is not the person calling that member.
      const quiet = quotes.map(quote => ({ ...quote, text: quote.text.replace(/@(?=[\p{L}\p{N}_-])/gu, '@\u2060') }))
      const body = quotes.length === 0 ? text : withQuotes(quiet, text.trim())
      attempt.current = attemptFor(attempt.current, { groupId, text: body })
      await sendToGroup(groupId, body, attempt.current.commandId)
      return quotes.map(quote => quote.id)
    },
    onSuccess: sent => {
      remove(sent)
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
    requestAnimationFrame(() => input.current?.focus())
  }, { sends: false })

  function submit() {
    if (locked.current || (text.trim() === '' && quotes.length === 0)) return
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
        <QuoteChips disabled={send.isPending} />
        {dictation.strip}
        <ComposerInput input={{
          ref: input, 'aria-label': tr('agents.groupMessage'), placeholder: tr('agents.writeToTheGroup'),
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
        )} action={<>{dictation.button}<ComposerSendButton type="submit" label={tr('agents.sendMessage')} disabled={send.isPending || (text.trim() === '' && quotes.length === 0)} /></>} />
        {send.error && <ErrorLine error={send.error} />}
      </ComposerFrame>
    </form>
  )
}
