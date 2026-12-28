// Compose the message box, its pickers and the delivery controls.

import { tr } from '@/i18n'
import { useSearch } from '@tanstack/react-router'
import { Square } from 'lucide-react'
import { type ReactNode, type RefObject, useEffect, useRef, useState } from 'react'
import { type TurnSettings } from '@/api/sessions'
import type { CatalogModel } from '@/api/harnesses'
import { Button } from '@/components/ui/button'
import type { SlashCommand } from '@/stream'
import { useCompanionSendProblem } from '@/desktop'
import { RequestWait } from '../request-wait'
import { ErrorLine } from '../error-line'
import { useOpenSettings } from '@/app/navigation'
import { MarkChips, marksSent, prepareMarks, usePageMarks, type PreparedMarks } from '@/app/page-marks'
import { QuoteChips, useQuotes, withQuotes } from '@/app/quote'
import { CallStrip, endCall, startCall, useLiveCall } from '@/app/live'
import { inThread, useUnsent } from '@/app/unsent'
import { type HeardReply, TalkButton, TalkStrip, useDictation, useTalk } from '@/app/voice'
import { type CarriedSend } from './carried-send'
import { type PendingImage } from './upload-images'
import { AYLUL_HARNESS } from './cli-picker'
import { useComposerInbox } from './composer-inbox'
import { ComposerBar } from './composer-bar'
import { FailureNote } from './failure-note'
import { LimitNote } from './limit-note'
import { OtherModel } from './other-model'
import type { Operation } from '@/api/threads'
import { draftEffort } from './draft-session'
import { ComposerFrame, ComposerInput, ComposerSendButton } from './composer-surface'
import { FocusChip, type PointedTask } from './focus-chip'
import { type SessionCommand, sessionCommand } from './session-commands'
import { slashMatches } from './slash-filter'
import { SlashMenu } from './slash-menu'
import { effortsKnown, sendable, withModel } from './turn-settings'
import { useSessionSettings } from './use-session-settings'
import { useImages } from './use-images'
import { useSend } from './use-send'
import { useStop } from './use-stop'
import { PendingImages } from './pending-images'
import type { Turn } from './turn-state'
import { type SessionView } from './use-session'

/** Where Send goes: the open thread's next turn, or a draft's first message,
 * whose `draft` makes the thread first and answers the turn's operation. */
export type SendTo =
  | { threadId: string }
  | { place: string; draft: (commandId: string, text: string, settings: TurnSettings, images: PendingImage[], changed: () => void) => Promise<string>; call?: (settings: TurnSettings) => Promise<void>; planId?: string; selectableModels?: boolean; draftModels?: readonly CatalogModel[] }

const NONE: readonly SlashCommand[] = []
const UNHEARD: HeardReply = { op: null, text: '', done: true }

export function Composer({
  to,
  carried = null,
  harness,
  harnessLabel,
  session,
  running,
  directory,
  known,
  commands = NONE,
  ring,
  onStarted,
  pointed,
  onPointed,
  agentProfile,
  inputRef,
  agentRole,
  heard,
  stopped = null,
}: {
  /** The conversation's latest turn, when none runs: a usage limit may have stopped it, or it failed. */
  stopped?: Operation | null
  agentRole?: string
  /** The open conversation's latest reply; given, the person can talk and hear it. */
  heard?: HeardReply
  to: SendTo
  /** A draft's first message whose turn failed once its thread existed: its
   * text, command and error, shown here as the draft showed them. */
  carried?: CarriedSend | null
  /** The thread's harness kind. */
  harness: string
  harnessLabel: string
  session: SessionView
  running: Turn | null
  directory: string | null | undefined
  /** Whether a turn is running is known yet; Send waits for it. */
  known: boolean
  /** The harness's `/` list; none opens no menu. */
  commands?: readonly SlashCommand[]
  ring?: ReactNode
  /** The start route answered: the turn exists before its events arrive. */
  onStarted: (operationId: string) => void
  /** The selected task sent with each message until the person clears it. */
  pointed: PointedTask | null
  /** Clears the chip for the task the person dismissed. */
  onPointed: (done: PointedTask) => void
  /** The live AYLUL agent whose settings belong to this conversation. */
  agentProfile?: string
  inputRef?: RefObject<HTMLTextAreaElement | null>
}) {
  const localMessageBox = useRef<HTMLTextAreaElement | null>(null)
  const messageBox = inputRef ?? localMessageBox
  const returnFromPlugins = useRef(false)
  const { settings: settingsSection } = useSearch({ from: '__root__' })
  const openSettings = useOpenSettings()
  useEffect(() => {
    if (settingsSection !== undefined || !returnFromPlugins.current) return
    let frame: number | undefined
    // The dialog restores focus on unmount, after its exit animation. Waiting for
    // removal keeps that restoration from taking focus back from the message box.
    const observer = new MutationObserver(restore)
    function restore() {
      if (document.querySelector('[role="dialog"]') !== null) return
      observer.disconnect()
      frame = requestAnimationFrame(() => {
        returnFromPlugins.current = false
        messageBox.current?.focus()
      })
    }
    observer.observe(document.body, { childList: true, subtree: true })
    restore()
    return () => {
      observer.disconnect()
      if (frame !== undefined) cancelAnimationFrame(frame)
    }
  }, [messageBox, settingsSection])
  const threadId = 'threadId' in to ? to.threadId : null
  const companionProblem=useCompanionSendProblem(threadId)
  const [prompt, setPrompt] = useUnsent('draft' in to ? to.place : inThread(to.threadId), 'text', carried?.text)
  const [carriedError, setCarriedError] = useState(carried?.error ?? null)
  const [continuedPlan, setContinuedPlan] = useState(carried?.planId)
  const planId = 'draft' in to ? to.planId : continuedPlan

  const marked = usePageMarks()
  const sentMarks = useRef<PreparedMarks | null>(null)
  const [preparing, setPreparing] = useState(false)
  const { quotes, remove: removeQuotes } = useQuotes()
  // Kept until Core takes the message that carried them.
  const sentQuotes = useRef<readonly string[]>([])
  // What of the box went with it: nothing, when the words were spoken past it.
  const sentDraft = useRef('')

  // Image callbacks run on delivery, after the selection hook has been composed.
  const { deliver, clearAttempt, sending, inFlight, error: sendError, anchorRecovery } = useSend({
    to, threadId, running, initialAttempt: carried?.attempt,
    imagesChanged: () => imagesChanged(),
    dropImages: sent => dropImages(sent),
    clearPrompt: () => {
      // Only what was sent leaves the box; what was added meanwhile stays.
      const sent = sentDraft.current
      if (sent !== '') setPrompt(now => now.startsWith(sent) ? now.slice(sent.length).trimStart() : now)
      if (sentMarks.current !== null) marksSent(sentMarks.current)
      sentMarks.current = null
      removeQuotes(sentQuotes.current)
    },
    clearContinuedPlan: () => setContinuedPlan(undefined),
    onStarted,
  })

  // The `/` menu: open while the whole text is `/name`; Escape closes
  // it on one text, and any change reopens it. A picked entry's hint shows
  // after the caret until the text changes.
  const [highlighted, setHighlighted] = useState(0)
  const [dismissed, setDismissed] = useState<string | null>(null)
  const [hint, setHint] = useState<{ text: string; hint: string } | null>(null)
  // `model` and `effort` act through the pickers, never as text.
  const [opened, setOpened] = useState<'model' | 'effort' | null>(null)
  const [slashFromMenu, setSlashFromMenu] = useState(false)
  const matches = slashMatches(commands, slashFromMenu ? '/' : prompt)
  const menu = matches !== null && matches.length > 0 && (slashFromMenu || dismissed !== prompt)
    ? matches : null
  const at = Math.min(highlighted, (menu?.length ?? 1) - 1)
  const pick = (command: SlashCommand) => {
    setSlashFromMenu(false)
    setHighlighted(0)
    if (command.name === 'model' || command.name === 'effort') {
      setPrompt('')
      setHint(null)
      setOpened(command.name)
      return
    }
    const text = `/${command.name} `
    clearAttempt()
    setPrompt(text)
    setHint(command.hint === null ? null : { text, hint: command.hint })
  }
  const act = (command: SessionCommand) => {
    if (command.kind === 'unknown') return setCarriedError(new Error(command.message))
    // No pickers without a session, and the effort picker waits, as it does
    // for the menu, until the session holds the chosen model.
    if (choices === null || settings === null) {
      return setCarriedError(new Error(tr('conversation.sessionNotReady')))
    }
    if (command.setting === 'effort' && !effortsKnown(menuChoices ?? choices, settings.model)) {
      return setCarriedError(new Error(tr('conversation.effortsKnownLater')))
    }
    setCarriedError(null)
    setPrompt('')
    if (command.kind === 'open') return setOpened(command.setting)
    if (command.setting === 'model') choose(withModel(menuChoices ?? choices, settings, command.id))
    else choose({ ...settings, effort: command.id })
  }

  const choices = session.state === 'ready' ? session.choices : null
  const { images, imageReason, filePicker, add: addImages, pick: pickPhotos, retry, remove, drop: dropImages, imagesChanged } = useImages(
    choices, threadId, inFlight, clearAttempt, setCarriedError, carried?.images,
  )
  const busy = sending || running !== null
  const { settings, note, choose: chooseSetting, switching, error: settingsError, resetError: resetSettingsError } =
    useSessionSettings(choices, busy, threadId, clearAttempt, threadId === null ? harness : undefined)
  const draftModels = 'draft' in to ? to.draftModels : undefined
  const menuChoices = draftModels !== undefined && settings !== null && choices !== null
    ? { ...choices, current: settings, efforts: draftModels.find(item => item.id === settings.model)?.efforts ?? [] }
    : choices
  const choose = (next: TurnSettings) => {
    chooseSetting(draftModels !== undefined && next.model !== settings?.model
      ? { ...next, effort: draftEffort(draftModels.find(item => item.id === next.model), null) }
      : next)
  }
  const { stop, isPending: stopping, error: stopError, label: stopLabel } = useStop(running)

  // Send waits until the session holds the chosen model: only then are the
  // efforts it runs with that model's.
  const ready =
    known &&
    !switching &&
    choices !== null &&
    settings !== null &&
    (('draft' in to && to.selectableModels === true) || effortsKnown(choices, settings.model)) &&
    sendable(choices, settings)
  const canSendText = (text: string) => ready && !inFlight && !preparing && (text.trim() !== '' || images.length > 0 || marked.length > 0 || quotes.length > 0) &&
    !images.some(image => image.error !== undefined) && (anchorRecovery === null || running === null)
  const canSend = canSendText(prompt)

  /** Sends the box's text, or `said`; answers whether it was taken. */
  const submit = (withoutAnchor = false, said?: string, fromBox = said === undefined) => {
    const typed = said ?? prompt
    const command = sessionCommand(typed, menuChoices)
    if (command !== null) { act(command); return true }
    const text = withQuotes(quotes, typed.trim())
    if (said === undefined ? !canSend : !canSendText(said) || settings === null) return false
    if (settings === null) return false
    setSlashFromMenu(false)
    setCarriedError(null)
    resetSettingsError()
    sentQuotes.current = quotes.map(quote => quote.id)
    sentDraft.current = fromBox ? typed : ''
    if (marked.length === 0) {
      sentMarks.current = null
      deliver({ text, settings, pointed, planId, images }, withoutAnchor)
      return true
    }
    // The page's marks go with the person's words: their picture is taken now, as they stand.
    setPreparing(true)
    void prepareMarks().then(marks => {
      sentMarks.current = marks
      const words = [text, marks?.text].filter(Boolean).join('\n\n')
      const pictures = imageReason === null ? marks?.images ?? [] : []
      deliver({ text: words, settings, pointed, planId, images: [...images, ...pictures] }, withoutAnchor)
    }).catch(setCarriedError).finally(() => setPreparing(false))
    return true
  }
  useComposerInbox({
    receive: ({ text, images: offered }) => {
      clearAttempt()
      if (text !== '') setPrompt(now => now.trim() === '' ? text : `${now.trimEnd()}\n\n${text}`)
      if (offered.length > 0) addImages(offered)
      messageBox.current?.focus()
    },
    send: () => { if (!submit()) messageBox.current?.focus() },
  })

  const dictation = useDictation((words, send) => {
    const text = prompt.trim() === '' ? words : `${prompt.trimEnd()} ${words}`
    clearAttempt()
    setPrompt(text)
    setDismissed(text)
    if (send) submit(false, text, true)
    else requestAnimationFrame(() => messageBox.current?.focus())
  })
  const talk = useTalk(heard ?? UNHEARD, words => submit(false, words))
  const call = useLiveCall()
  const inCall = threadId !== null && call?.threadId === threadId && call.phase !== 'ended'
  const firstCall = 'draft' in to ? to.call : undefined
  const [opening, setOpening] = useState(false)
  const callNow = () => {
    if (threadId !== null) return void startCall(threadId)
    if (firstCall === undefined || settings === null) return
    setOpening(true)
    setCarriedError(null)
    void firstCall(settings).catch(setCarriedError).finally(() => setOpening(false))
  }

  const error = sendError ?? stopError ?? settingsError ?? carriedError

  return (
      <ComposerFrame
        onKeyDown={e => {
          if (e.ctrlKey && e.key.toLowerCase() === 'u') {
            e.preventDefault()
            pickPhotos()
          }
        }}
        onDragOver={e => { if (e.dataTransfer.types.includes('Files')) e.preventDefault() }}
        onDrop={e => {
          if (e.dataTransfer.files.length === 0) return
          e.preventDefault()
          addImages(Array.from(e.dataTransfer.files))
        }}
      >
        <input
          ref={filePicker}
          type="file"
          accept="image/*"
          multiple
          hidden
          aria-label={tr('conversation.addPhotos')}
          disabled={imageReason !== null || inFlight}
          onChange={e => { addImages(Array.from(e.target.files ?? [])); e.target.value = '' }}
        />
        <RequestWait pending={inFlight || switching || stopping} requestKey={stopping?'stop':switching?'settings':'send'} />
        <QuoteChips disabled={inFlight || preparing} />
        <MarkChips disabled={inFlight || preparing} />
        <PendingImages
          images={images}
          threadId={threadId}
          inFlight={inFlight}
          onRetry={retry}
          onRemove={remove}
        />

        {pointed !== null && <FocusChip pointed={pointed} onClear={() => onPointed(pointed)} />}
        {threadId !== null && <CallStrip threadId={threadId} />}
        {talk.on ? <TalkStrip phase={talk.phase} level={talk.level} problem={talk.problem}
          onInterrupt={talk.interrupt} onEnd={talk.stop} /> : dictation.strip}
        <ComposerInput input={{
              ref: messageBox,
              value: prompt,
              readOnly: inFlight,
              onPaste: e => {
                const files = Array.from(e.clipboardData.files).filter(file => file.type.startsWith('image/'))
                if (files.length === 0) return
                e.preventDefault()
                addImages(files)
              },
              onChange: e => {
                clearAttempt()
                setSlashFromMenu(false)
                setPrompt(e.target.value)
                // Any change reopens a dismissed menu if the text still qualifies.
                setHighlighted(0)
                setDismissed(null)
                if (hint?.text !== e.target.value) setHint(null)
              },
              onKeyDown: e => {
                if (e.nativeEvent.isComposing) return
                // Shift+Enter inserts a newline, which closes the menu.
                if (menu !== null && !(e.key === 'Enter' && e.shiftKey)) {
                  const keys: Record<string, () => void> = {
                    ArrowDown: () => setHighlighted((at + 1) % menu.length),
                    ArrowUp: () => setHighlighted((at - 1 + menu.length) % menu.length),
                    Tab: () => pick(menu[at]),
                    Enter: () => pick(menu[at]),
                    Escape: () => {
                      setSlashFromMenu(false)
                      setDismissed(prompt)
                    },
                  }
                  const key = keys[e.key]
                  if (key !== undefined) {
                    e.preventDefault()
                    key()
                    return
                  }
                }
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault()
                  submit()
                }
              },
              placeholder: harness === AYLUL_HARNESS ? tr('conversation.askAylul') : agentRole === 'ui_ux' ? tr('conversation.askTheDesigner') : tr('conversation.askThePlanner'),
              'aria-label': tr('conversation.message'),
            }}
          overlay={<>
            {menu !== null && (
              <SlashMenu items={menu} highlighted={at} onPick={pick} onHighlight={setHighlighted} />
            )}
            {hint !== null && hint.text === prompt && (
              <div
                aria-hidden
                dir="auto"
                className="pointer-events-none absolute inset-0 overflow-hidden px-2 py-1 text-start text-sm break-words whitespace-pre-wrap"
              >
                <span className="invisible">{prompt}</span>
                <span className="text-faint-foreground">{hint.hint}</span>
              </div>
            )}
          </>}
          action={<>{!talk.on && !inCall && dictation.button}{(heard !== undefined || firstCall !== undefined) && <TalkButton
            on={talk.on || inCall} disabled={opening || (threadId === null && !ready)} onCall={callNow}
            onStart={heard === undefined ? undefined : talk.start} onStop={() => talk.on ? talk.stop() : endCall()} />}{running === null ? (
            <ComposerSendButton
              onClick={() => submit()}
              disabled={!canSend}
              label={anchorRecovery === 'clear' ? tr('conversation.sendWithoutTheAnchor') : tr('conversation.send')}
            />
          ) : (
            <Button
              variant="outline"
              onClick={() => stop(running.id)}
              disabled={stopping}
              className="rounded-xl border-destructive-border bg-destructive/15 text-destructive-foreground shadow-2xs transition-all hover:bg-destructive/25 hover:text-destructive-foreground"
            >
              <Square className="size-3 fill-current" />
              {stopLabel}
            </Button>
          )}</>} />
        {stopped?.limit != null && running === null && (
          <LimitNote cut={stopped.limit} model={stopped.invocation?.requested_model} account={tr('conversation.yourAccount2', { harnessLabel })}>
            {harness === 'claude-code' && (choices?.models.some(model => model.provider !== null)
              ? <Button type="button" variant="outline" size="xs" onClick={() => setOpened('model')}>{tr('conversation.goOnWithAnotherModel')}</Button>
              : <Button type="button" variant="outline" size="xs" onClick={() => openSettings('providers')}>{tr('conversation.addAProvider')}</Button>)}
          </LimitNote>
        )}
        {stopped?.status_kind === 'Failed' && stopped.limit == null && stopped.failure_reason && running === null && (
          <FailureNote reason={stopped.failure_reason} />
        )}
        <ComposerBar
          harnessLabel={harnessLabel}
          session={session.state === 'ready' && menuChoices !== null ? { state: 'ready', choices: menuChoices } : session}
          settings={settings}
          onSettings={choose}
          changingModel={switching}
          sessionless={threadId === null}
          selectableModels={'draft' in to && to.selectableModels === true}
          harness={harness}
          directory={directory}
          note={note}
          ring={ring}
          opened={opened}
          onOpened={setOpened}
          messageBox={messageBox}
          elsewhere={threadId !== null && harness === 'claude-code'
            ? <OtherModel threadId={threadId} harness={harness} account={tr('conversation.yourAccount', { harnessLabel })} /> : undefined}
          imageReason={imageReason}
          onPhotos={pickPhotos}
          onSlashCommands={() => {
            setHighlighted(0)
            setDismissed(null)
            setHint(null)
            setSlashFromMenu(true)
          }}
          onPlugins={harness === AYLUL_HARNESS && agentProfile !== undefined ? () => {
            returnFromPlugins.current = true
            openSettings('agents', agentProfile)
          } : undefined}
        />
        {error !== null && <ErrorLine error={error} />}
        {anchorRecovery === 'set' && <Button variant="outline" size="sm"
          disabled={!canSend}
          onClick={() => submit(true)}>{tr('conversation.sendWithoutTheAnchor')}</Button>}
        {companionProblem && (
          <p role="status" className="text-xs text-muted-foreground">{companionProblem}</p>
        )}
      </ComposerFrame>
  )
}
