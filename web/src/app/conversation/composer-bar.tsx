// One job: the flat row under the message box — on the left
// `+`, mode and folder; on the right model, effort and the context ring —
// every menu built from what the harness session offers.

import { useQuery } from '@tanstack/react-query'
import { ChevronDown, Folder, Plus } from 'lucide-react'
import { type ReactNode, type RefObject, useRef } from 'react'
import { harnessesQuery, modeDescription, policyOf } from '@/api/harnesses'
import type { Choice, TurnSettings } from '@/api/sessions'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { effortsKnown, labelOf, withModel } from './turn-settings'
import type { SessionView } from './use-session'

export function ComposerBar({
  harness,
  harnessLabel,
  session,
  settings,
  onSettings,
  changingModel,
  sessionless = false,
  selectableModels = false,
  directory,
  note,
  ring,
  opened = null,
  onOpened,
  onSlashCommands,
  onPlugins,
  messageBox,
  onPhotos,
  imageReason,
}: {
  /** The thread's harness kind, whose mode policy describes each mode. */
  harness: string
  harnessLabel: string
  session: SessionView
  /** `null` until the session has answered. */
  settings: TurnSettings | null
  onSettings: (next: TurnSettings) => void
  /** A session setting is being changed. */
  changingModel: boolean
  /** A draft: no session exists yet, so the model is not chosen until the
   * first message opens one. */
  sessionless?: boolean
  selectableModels?: boolean
  directory: string | null | undefined
  /** Why the settings moved on their own, if they did. */
  note: string | null
  ring?: ReactNode
  /** The picker `/model` or `/effort` opened, until it closes. */
  opened?: 'model' | 'effort' | null
  onOpened?: (opened: 'model' | 'effort' | null) => void
  onSlashCommands: () => void
  onPlugins?: () => void
  onPhotos: () => void
  imageReason: string | null
  messageBox: RefObject<HTMLTextAreaElement | null>
}) {
  const t = useMessages(conversationMessages)
  const openingPlugins = useRef(false)
  // Without `onOpened` the menus open on their own.
  const openAs = (setting: 'model' | 'effort') =>
    onOpened === undefined
      ? {}
      : { open: opened === setting, onOpenChange: (open: boolean) => onOpened(open ? setting : null) }
  const choices = session.state === 'ready' ? session.choices : null
  const noMode = choices !== null && !choices.modes.some((m) => m.enabled)
  const policy = policyOf(useQuery(harnessesQuery).data, harness)

  return (
    <div className="space-y-1.5">
      <div className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
        <DropdownMenu onOpenChange={(open) => { if (open) openingPlugins.current = false }}>
          <DropdownMenuTrigger
            render={
              <Button
                variant="ghost"
                size="icon-xs"
                aria-label={t('add')}
                className="rounded-lg border border-border/60 bg-card/60 hover:border-accent-line/40 hover:bg-accent/20"
              />
            }
          >
            <Plus />
          </DropdownMenuTrigger>
          <DropdownMenuContent
            align="start"
            side="top"
            finalFocus={() => openingPlugins.current ? false : messageBox.current}
          >
            <DropdownMenuItem
              disabled={imageReason !== null}
              title={imageReason ?? 'Ctrl+U'}
              onClick={onPhotos}
            >
              <span className="flex flex-col">
                <span>{t('addPhotos')}</span>
                <span className="text-xs text-muted-foreground">{imageReason ?? 'Ctrl+U'}</span>
              </span>
            </DropdownMenuItem>
            <DropdownMenuItem onClick={onSlashCommands}>{t('slashCommands')}</DropdownMenuItem>
            {onPlugins !== undefined && (
              <DropdownMenuItem onClick={() => {
                openingPlugins.current = true
                onPlugins()
              }}>{t('plugins')}</DropdownMenuItem>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
        {session.state === 'connecting' && (
          <span className="rounded-lg border border-border/50 bg-card/50 px-2 py-0.5 text-muted-foreground">
            {t('connectingTo', { name: harnessLabel })}
          </span>
        )}
        {session.state === 'failed' && (
          <span className="flex min-w-0 items-center gap-2 px-1.5">
            <ErrorLine error={session.error} />
            <Button variant="outline" size="xs" onClick={session.retry}>
              {t('retry')}
            </Button>
          </span>
        )}
        {choices !== null && settings !== null && (
          <Setting
            title={t('mode')}
            options={choices.modes}
            value={settings.mode}
            disabled={changingModel}
            describe={(mode) => modeDescription(policy, mode)}
            onChange={(mode) => onSettings({ ...settings, mode })}
          />
        )}
        {directory != null && (
          <span
            className="flex min-w-0 items-center gap-1.5 rounded-lg border border-border/50 bg-card/50 px-2 py-0.5"
            title={directory}
          >
            <Folder aria-hidden className="size-3.5 shrink-0 text-accent-line/80" />
            <span className="truncate font-mono text-2xs text-faint-foreground">
              <span className="sr-only">{t('runsIn')}</span>
              {directory}
            </span>
          </span>
        )}
        <span className="ms-auto flex shrink-0 items-center gap-1.5">
          {choices !== null && settings !== null && (
            <>
              <Setting
                title={t('model')}
                options={choices.models}
                value={settings.model}
                disabled={changingModel || (sessionless && !selectableModels)}
                onChange={(model) => onSettings(withModel(choices, settings, model))}
                {...openAs('model')}
              />
              {/* Efforts belong to the model the session holds: until it
                  answers the chosen one they are unknown, and the menu keeps
                  the effort, disabled. A model that offers none has no menu. */}
              {settings.effort !== null && (
                <Setting
                  title={t('effort')}
                  options={choices.efforts}
                  value={settings.effort}
                  disabled={changingModel || !effortsKnown(choices, settings.model)}
                  onChange={(effort) => onSettings({ ...settings, effort })}
                  {...openAs('effort')}
                />
              )}
            </>
          )}
          {ring}
        </span>
      </div>
      {note !== null && <p className="px-1 text-xs text-muted-foreground">{note}</p>}
      {noMode && (
        <p className="px-1 text-xs text-destructive-foreground">
          {t('noModeAllowed', { name: harnessLabel })}
        </p>
      )}
    </div>
  )
}

/** One setting's menu. A choice that cannot be picked is shown disabled with
 * the reason the session gave; `describe` adds a line saying what one allows. */
function Setting({
  title,
  options,
  value,
  onChange,
  disabled = false,
  describe,
  open,
  onOpenChange,
}: {
  title: string
  options: readonly Choice[]
  value: string
  onChange: (id: string) => void
  disabled?: boolean
  describe?: (id: string) => string | null
  /** Held by the composer when `/model` or `/effort` may open it. */
  open?: boolean
  onOpenChange?: (open: boolean) => void
}) {
  return (
    <DropdownMenu open={open} onOpenChange={onOpenChange}>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="xs"
            title={title}
            aria-label={title}
            disabled={disabled}
            className="rounded-lg border border-border/60 bg-card/70 text-foreground/90 hover:border-accent-line/45 hover:bg-accent/20"
          />
        }
      >
        {labelOf(options, value)}
        <ChevronDown aria-hidden className="text-accent-line" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" side="top">
        <DropdownMenuGroup>
          <DropdownMenuLabel>{title}</DropdownMenuLabel>
          <DropdownMenuRadioGroup value={value} onValueChange={(v: string) => onChange(v)}>
            {options.map((o) => (
              <DropdownMenuRadioItem key={o.id} value={o.id} disabled={!o.enabled}>
                <span className="flex flex-col">
                  <span>{o.label}</span>
                  {describe?.(o.id) != null && (
                    <span className="max-w-64 text-xs text-muted-foreground">
                      {describe(o.id)}
                    </span>
                  )}
                  {!o.enabled && o.reason !== null && (
                    <span className="text-xs text-muted-foreground">{o.reason}</span>
                  )}
                </span>
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
