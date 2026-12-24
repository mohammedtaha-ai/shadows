// Compose the message box, its pickers and the delivery controls.

import { useSearch } from '@tanstack/react-router'
import { Square } from 'lucide-react'
import { type ReactNode, type RefObject, useEffect, useRef, useState } from 'react'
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
import { type CarriedSend } from './carried-send'
import { type PendingImage } from './upload-images'
import { AYLUL_HARNESS } from './cli-picker'
import { ComposerBar } from './composer-bar'
import { draftEffort } from './draft-session'
import { ComposerFrame, ComposerInput, ComposerSendButton } from './composer-surface'
import { ComposerTools } from './composer-tools'
import { FocusChip, type PointedTask } from './focus-chip'
import { keepText, keptDraft } from './kept-drafts'
import { type SessionCommand, sessionCommand } from './session-commands'
import { slashMatches } from './slash-filter'
import { SlashMenu } from './slash-menu'
import { effortsKnown, sendable, withModel } from './turn-settings'
import { useDictation } from './use-dictation'
import { DictationButton, ReadAloudButton } from './voice-buttons'
import { useSessionSettings } from './use-session-settings'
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
  inputRef,
  agentRole,
}: {
  agentRole?: string
  /** A draft's pickers of where the conversation starts, under the box. */
  lead?: ReactNode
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
  const t = useMessages(conversationMessages)
  const { locale } = useLocale()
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
  const place = 'draft' in to ? to.place : null
  const [prompt, setPrompt] = useState(() => carried?.text ?? (place === null ? '' : keptDraft(place)?.text ?? ''))
  useEffect(() => {
    if (place !== null) keepText(place, prompt)
  }, [place, prompt])
  const [carriedError, setCarriedError] = useState(carried?.error ?? null)
  const [continuedPlan, setContinuedPlan] = useState(carried?.planId)
  const planId = 'draft' in to ? to.planId : continuedPlan

  // Image callbacks run on delivery, after the selection hook has been composed.
  const { deliver, clearAttempt, sending, inFlight, error: sendError, anchorRecovery } = useSend({
    to, threadId, running, initialAttempt: carried?.attempt,
    imagesChanged: () => imagesChanged(),
    dropImages: sent => dropImages(sent),
    clearPrompt: () => setPrompt(''),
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
      return setCarriedError(new Error(t('sessionNotReady')))
    }
    if (command.setting === 'effort' && !effortsKnown(menuChoices ?? choices, settings.model)) {
      return setCarriedError(new Error(t('effortsKnownOnce')))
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
  const canSend = ready && !inFlight && (prompt.trim() !== '' || images.length > 0) &&
    !images.some(image => image.error !== undefined) && (anchorRecovery === null || running === null)

  const submit = (withoutAnchor = false) => {
    const command = sessionCommand(prompt, menuChoices, t)
    if (command !== null) return act(command)
    const text = prompt.trim()
    if (!canSend || settings === null) return
    setSlashFromMenu(false)
    setCarriedError(null)
    resetSettingsError()
    deliver({ text, settings, pointed, planId, images }, withoutAnchor)
  }

  const empty = prompt.trim() === '' && images.length === 0
  const dictation = useDictation(locale, (text) => {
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
          disabled={imageReason !== null || inFlight}
          onChange={e => { addImages(Array.from(e.target.files ?? [])); e.target.value = '' }}
        />
        <RequestWait pending={inFlight || switching || stopping} requestKey={stopping?'stop':switching?'settings':'send'} />
        <PendingImages
          images={images}
          threadId={threadId}
          inFlight={inFlight}
          onRetry={retry}
          onRemove={remove}
        />

        {pointed !== null && <FocusChip pointed={pointed} onClear={() => onPointed(pointed)} />}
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
              placeholder: agentRole === 'ui_ux' ? t('askDesigner') : threadId === null ? t('describeTask')
                : harness === AYLUL_HARNESS ? t('askAylul') : t('askPlanner'),
              'aria-label': t('message'),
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
          action={running === null ? <>
            <DictationButton dictation={dictation} disabled={inFlight} />
            {/* An empty box has nothing to send; the last place is the voice's until it does. */}
            <span className="grid place-items-center *:[grid-area:1/1]">
              <ComposerSendButton
                onClick={() => submit()}
                disabled={!canSend}
                idle={empty}
                label={anchorRecovery === 'clear' ? t('sendWithoutAnchor') : t('send')}
              />
              {empty && <ReadAloudButton className="z-10" />}
            </span>
          </> : (
            <Button
              variant="outline"
              size="sm"
              onClick={() => stop(running.id)}
              disabled={stopping}
              className="border-destructive-border bg-destructive/15 text-destructive-foreground hover:bg-destructive/25 hover:text-destructive-foreground"
            >
              <Square className="size-3 fill-current" />
              {stopLabel}
            </Button>
          )} />
        <ComposerBar
          harnessLabel={harnessLabel}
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
        {dictation.problem !== null && (
          <p role="status" className="text-xs text-muted-foreground">{t(dictation.problem === 'refused' ? 'micRefused' : 'dictationFailed')}</p>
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
