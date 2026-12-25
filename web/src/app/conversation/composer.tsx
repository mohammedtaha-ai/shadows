// Compose the message box, its pickers and the delivery controls.

import { useSearch } from '@tanstack/react-router'
import { Square } from 'lucide-react'
import { type ReactNode, type RefObject, useEffect, useId, useRef, useState } from 'react'
import { type TurnSettings } from '@/api/sessions'
import type { CatalogModel } from '@/api/harnesses'
import { Button } from '@/components/ui/button'
import type { SlashCommand } from '@/stream'
import { useCompanionSendProblem } from '@/desktop'
import { useLocale, useMessages } from '@/i18n'
import { RequestWait } from '../request-wait'
import { conversationMessages } from './conversation-messages'
import { ErrorLine } from '../error-line'
import { useOpenSettings } from '@/app/navigation'
import { MarkChips, marksSent, prepareMarks, usePageMarks, type PreparedMarks } from '@/app/page-marks'
import { type Handover, type HeardReply, TalkButton, TalkStrip, useDictation, useTalk, useUnsentWords } from '@/app/voice'
import { type CarriedSend } from './carried-send'
import { type PendingImage } from './upload-images'
import { AYLUL_HARNESS } from './cli-picker'
import { useComposerInbox } from './composer-inbox'
import { ComposerBar } from './composer-bar'
import { draftEffort } from './draft-session'
import { ComposerFrame, ComposerInput, ComposerSendButton } from './composer-surface'
import { ComposerTools } from './composer-tools'
import { FocusChip, type PointedTask } from './focus-chip'
import { useFocusReturn, useOpenedFocus } from '../focus-return'
import { useForgetDeleted } from './forget-deleted'
import { type SessionCommand, sessionCommand } from './session-commands'
import { slashMatches } from './slash-filter'
import { SlashMenu } from './slash-menu'
import { effortsKnown, sendable, withModel } from './turn-settings'
import { useDictation as useLocalDictation } from './use-dictation'
import { DictationButton, ReadAloudButton } from './voice-buttons'
import { useSessionSettings } from './use-session-settings'
import { useUnsentMessage } from './unsent-message'
import { useImages } from './use-images'
import { useSend } from './use-send'
import { useStop } from './use-stop'
import { PendingImages } from './pending-images'
import type { Turn } from './turn-state'
import { type SessionView } from './use-session'

/** Where Send goes: the open thread's next turn, or a draft's first message,
 * whose `draft` makes the thread first and answers the turn's operation. Its
 * text is kept at `place` until then. */
export type SendTo =
  | { threadId: string }
  | { place: string; draft:(commandId: string, text: string, settings: TurnSettings, images: PendingImage[], changed: () => void) => Promise<string>; planId?: string; selectableModels?: boolean; draftModels?: readonly CatalogModel[] }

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
  lead,
  onStarted,
  pointed,
  onPointed,
  agentProfile,
  elonModel,
  inputRef,
  agentRole,
  heard,
  onTalkChange,
}: {
  agentRole?: string
  /** A draft's pickers of where the conversation starts, under the box. */
  lead?: ReactNode
  /** The open conversation's latest reply; given, the person can talk and hear it. */
  heard?: HeardReply
  onTalkChange?: (active: boolean) => void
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
  elonModel?: boolean
  inputRef?: RefObject<HTMLTextAreaElement | null>
}) {
  const t = useMessages(conversationMessages)
  const { locale } = useLocale()
  const localMessageBox = useRef<HTMLTextAreaElement | null>(null)
  const messageBox = inputRef ?? localMessageBox
  const waits = useId()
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
  const place = 'draft' in to ? to.place : null
  const { message: unsentMessage, text: prompt, setText: setPrompt, planId: continuedPlan, clearPlan, setPictures, kept } =
    useUnsentMessage(threadId, place, carried)
  useForgetDeleted()
  const unsent = useUnsentWords(prompt, setPrompt, unsentMessage.waiting)
  const [carriedError, setCarriedError] = useState(carried?.error ?? null)
  const planId = 'draft' in to ? to.planId : continuedPlan

  const marked = usePageMarks()
  const sentMarks = useRef<PreparedMarks | null>(null)
  const [preparing, setPreparing] = useState(false)

  // Image callbacks run on delivery, after the selection hook has been composed.
  const { deliver, clearAttempt, sending, inFlight, boxInFlight, error: sendError, anchorRecovery } = useSend({
    to, threadId, running, unsent: unsentMessage, keep: unsent.keep,
    imagesChanged: () => imagesChanged(),
    dropImages: sent => {
      dropImages(sent)
      // Also when the person left meanwhile, and no page counts them any more.
      if (threadId !== null) setPictures(0)
    },
    clearPrompt: ({ words, spoken }) => {
      if (spoken) unsent.sent(words)
      // What joined the box while its text was on its way is not sent yet.
      else setPrompt(now => now.startsWith(words) ? now.slice(words.length).trimStart() : now)
      if (sentMarks.current !== null) marksSent(sentMarks.current)
      sentMarks.current = null
    },
    clearContinuedPlan: clearPlan,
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
    setPrompt(text)
    clearAttempt()
    setHint(command.hint === null ? null : { text, hint: command.hint })
  }
  /** Answers whether the command was carried out; the box is emptied only of one typed there. */
  const act = (command: SessionCommand, spoken: boolean): boolean => {
    const refuse = (message: string) => { setCarriedError(new Error(message)); return false }
    if (command.kind === 'unknown') return refuse(command.message)
    // No pickers without a session, and the effort picker waits, as it does
    // for the menu, until the session holds the chosen model.
    if (choices === null || settings === null) return refuse(t('sessionNotReady'))
    if (command.setting === 'effort' && !effortsKnown(menuChoices ?? choices, settings.model)) return refuse(t('effortsKnownOnce'))
    setCarriedError(null)
    if (!spoken) setPrompt('')
    if (command.kind === 'open') setOpened(command.setting)
    else if (command.setting === 'model') choose(withModel(menuChoices ?? choices, settings, command.id))
    else choose({ ...settings, effort: command.id })
    return true
  }

  const choices = session.state === 'ready' ? session.choices : null
  const { images, missing, imageReason, filePicker, add: addImages, pick: pickPhotos, retry, remove, drop: dropImages, imagesChanged } = useImages(
    choices, threadId, boxInFlight, clearAttempt, setCarriedError, carried?.images, unsentMessage.pictures,
  )
  const pictures = images.length || missing
  useEffect(() => setPictures(pictures), [setPictures, pictures])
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
  useOpenedFocus(threadId)
  // Send is disabled once pressed: the keyboard goes to the box, where the next words go.
  useFocusReturn(boxInFlight)

  // Send waits until the session holds the chosen model: only then are the
  // efforts it runs with that model's.
  const ready =
    known &&
    !switching &&
    choices !== null &&
    settings !== null &&
    (('draft' in to && to.selectableModels === true) || effortsKnown(choices, settings.model)) &&
    sendable(choices, settings)
  const canSendText = (text: string) => ready && !inFlight && !preparing && (text.trim() !== '' || images.length > 0 || marked.length > 0) &&
    !images.some(image => image.error !== undefined) && (anchorRecovery === null || running === null)
  const canSend = canSendText(prompt)
  // A second press can come before the page is drawn again, when `inFlight` still reads false.
  const taken = useRef(false)
  const hold = (delivery: Promise<'delivered' | 'failed'>) => {
    taken.current = true
    return delivery.finally(() => { taken.current = false })
  }

  /** Hands `words` over to be sent: the box's text, or what was said aloud. Spoken words leave
   * the box alone, and wait in it when they could not be sent. */
  const handOver = (words: string, { withoutAnchor = false, spoken = false } = {}): Handover => {
    const command = sessionCommand(words, menuChoices, t)
    if (command !== null) {
      if (!act(command, spoken) && spoken) unsent.keep(words)
      return { kind: 'handled' }
    }
    if (settings === null || taken.current || !canSendText(words)) {
      const lasting = session.state === 'failed' || images.some(image => image.error !== undefined) ||
        (choices !== null && settings !== null && !sendable(choices, settings))
      return { kind: 'refused', passing: !lasting }
    }
    setSlashFromMenu(false)
    setCarriedError(null)
    resetSettingsError()
    const message = { text: words.trim(), settings, pointed, planId, images, words, spoken }
    const sendMarked = async () => {
      // The page's marks go with the person's words: their picture is taken now, as they stand.
      setPreparing(true)
      try {
        const marks = await prepareMarks()
        sentMarks.current = marks
        const text = [message.text, marks?.text].filter(Boolean).join('\n\n')
        const pictures = imageReason === null ? marks?.images ?? [] : []
        return deliver({ ...message, text, images: [...images, ...pictures] }, withoutAnchor)
      } catch (error) {
        setCarriedError(error as Error)
        if (spoken) unsent.keep(words)
        return 'failed'
      } finally {
        setPreparing(false)
      }
    }
    if (marked.length === 0) sentMarks.current = null
    return { kind: 'accepted', delivery: hold(marked.length === 0 ? deliver(message, withoutAnchor) : sendMarked()) }
  }
  /** Sends what is typed; answers whether it was taken. */
  const submit = (withoutAnchor = false, typed = prompt) => handOver(typed, { withoutAnchor }).kind !== 'refused'
  useComposerInbox({
    threadId,
    again: message => {
      if (!ready || taken.current || inFlight || preparing || running !== null) return null
      setCarriedError(null)
      resetSettingsError()
      const { text } = message
      return hold(deliver({ text, settings, pointed: null, planId: undefined, images: [], words: text, spoken: false, again: message }))
    },
    receive: ({ text, images: offered }) => {
      clearAttempt()
      // Pressed again, what names the thing is there already.
      if (text !== '') setPrompt(now => now.trim() === '' ? text : now.includes(text.trim()) ? now : `${now.trimEnd()}\n\n${text}`)
      if (offered.length > 0) addImages(offered)
      messageBox.current?.focus()
    },
    send: () => { if (!submit()) messageBox.current?.focus() },
  })

  const dictation = useDictation((words, send) => {
    const text = prompt.trim() === '' ? words : `${prompt.trimEnd()} ${words}`
    setPrompt(text)
    clearAttempt()
    setDismissed(text)
    if (send) submit(false, text)
    else requestAnimationFrame(() => messageBox.current?.focus())
  })
  const talk = useTalk(heard ?? UNHEARD, {
    running: running?.id ?? null,
    send: words => handOver(words, { spoken: true }),
    keep: unsent.keep,
  })

  useEffect(() => {
    if (!talk.on) return
    window.speechSynthesis?.cancel()
    onTalkChange?.(true)
    return () => onTalkChange?.(false)
  }, [talk.on, onTalkChange])

  const empty = prompt.trim() === '' && images.length === 0 && marked.length === 0
  const local = useLocalDictation(locale, (text) => {
    clearAttempt()
    setPrompt(before => before.trim() === '' ? text : `${before.trimEnd()} ${text}`)
  })
  const error = sendError ?? stopError ?? settingsError ?? carriedError
  const shownSession: SessionView = session.state === 'ready' && menuChoices !== null
    ? { state: 'ready', choices: menuChoices } : session

  return (
      <ComposerFrame
        centered={threadId === null}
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
          aria-label={t('addPhotos')}
          disabled={imageReason !== null || boxInFlight}
          onChange={e => { addImages(Array.from(e.target.files ?? [])); e.target.value = '' }}
        />
        <RequestWait pending={inFlight || switching || stopping} requestKey={stopping?'stop':switching?'settings':'send'} />
        <MarkChips disabled={inFlight || preparing} />
        <PendingImages
          images={images}
          threadId={threadId}
          inFlight={inFlight}
          onRetry={retry}
          onRemove={remove}
        />

        {pointed !== null && <FocusChip pointed={pointed} onClear={() => onPointed(pointed)} />}
        {talk.on ? <TalkStrip phase={talk.phase} level={talk.level} problem={talk.problem}
          onInterrupt={talk.interrupt} onEnd={talk.stop} /> : dictation.strip}
        <ComposerInput input={{
              ref: messageBox,
              value: prompt,
              readOnly: boxInFlight,
              onPaste: e => {
                const files = Array.from(e.clipboardData.files).filter(file => file.type.startsWith('image/'))
                if (files.length === 0) return
                e.preventDefault()
                addImages(files)
              },
              onChange: e => {
                setPrompt(e.target.value)
                clearAttempt()
                setSlashFromMenu(false)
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
              placeholder: agentRole === 'ui_ux' ? t('askDesigner') : threadId === null ? t('describeTask')
                : harness === AYLUL_HARNESS ? t('askAylul') : t('askPlanner'),
              'aria-label': t('message'),
              'aria-describedby': running === null ? undefined : waits,
            }}
          overlay={<>
            {menu !== null && (
              <SlashMenu items={menu} highlighted={at} onPick={pick} onHighlight={setHighlighted} />
            )}
            {hint !== null && hint.text === prompt && (
              <div
                aria-hidden
                dir="auto"
                className="pointer-events-none absolute inset-0 overflow-hidden px-2 py-0.5 text-start text-[0.9375rem]/6 break-words whitespace-pre-wrap"
              >
                <span className="invisible">{prompt}</span>
                <span className="text-faint-foreground">{hint.hint}</span>
              </div>
            )}
          </>}
          tools={<ComposerTools
            harness={harness}
            harnessLabel={harnessLabel}
            session={shownSession}
            settings={settings}
            onSettings={choose}
            changing={switching}
            messageBox={messageBox}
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
          />}
          action={<>
            {/* Away from the last place, which is Send's before the agent works, while it does and after. */}
            {running !== null && <Button
              variant="outline"
              size="sm"
              onClick={e => stop(running.id, e.currentTarget)}
              disabled={stopping}
              className="me-2 border-destructive-border bg-destructive/15 text-destructive-foreground hover:bg-destructive/25 hover:text-destructive-foreground"
            >
              <Square className="size-3 fill-current" />
              {stopLabel}
            </Button>}
            {!talk.on && !local.listening && dictation.button}
            {heard !== undefined && !local.listening && !dictation.active &&
              <TalkButton on={talk.on} onStart={talk.start} onStop={talk.stop} />}
            {!talk.on && !dictation.active && <DictationButton dictation={local} disabled={inFlight} />}
            {/* An empty box has nothing to send; the last place is the voice's until it does. */}
            <span className="grid place-items-center *:[grid-area:1/1]">
              <ComposerSendButton
                onClick={() => submit()}
                disabled={!canSend}
                idle={empty && running === null}
                label={running !== null ? t('addForNext') : anchorRecovery === 'clear' ? t('sendWithoutAnchor') : t('send')}
              />
              {empty && !talk.on && running === null && <ReadAloudButton className="z-10" />}
            </span>
          </>} />
        {running !== null && <p id={waits} className="px-2 text-xs text-muted-foreground">{t('addWaits')}</p>}
        <ComposerBar
          harnessLabel={harnessLabel}
          elonModel={elonModel}
          session={shownSession}
          settings={settings}
          onSettings={choose}
          changingModel={switching}
          sessionless={threadId === null}
          selectableModels={'draft' in to && to.selectableModels === true}
          directory={directory}
          note={note}
          lead={lead}
          ring={ring}
          opened={opened}
          onOpened={setOpened}
        />
        {error !== null && <ErrorLine error={error} />}
        {missing > 0 && <p role="status" className="text-xs text-muted-foreground">{t('picturesNotKept')}</p>}
        {!kept && prompt !== '' && <p role="status" className="text-xs text-muted-foreground">{t('wordsNotKept')}</p>}
        {local.problem !== null && (
          <p role="status" className="text-xs text-muted-foreground">{t(local.problem === 'refused' ? 'micRefused' : 'dictationFailed')}</p>
        )}
        {anchorRecovery === 'set' && <Button variant="outline" size="sm"
          disabled={!canSend}
          onClick={() => submit(true)}>{t('sendWithoutAnchor')}</Button>}
        {companionProblem && (
          <p role="status" className="text-xs text-muted-foreground">{companionProblem}</p>
        )}
      </ComposerFrame>
  )
}
