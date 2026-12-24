// One job: the flat row under the message box — where the message runs on one
// side; its model, effort and context on the other.

import { Folder } from 'lucide-react'
import type { ReactNode } from 'react'
import type { TurnSettings } from '@/api/sessions'
import { Ltr, useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { SettingMenu } from './setting-menu'
import { effortsKnown, withModel } from './turn-settings'
import type { SessionView } from './use-session'
import { useSettingNames } from '@/app/setting-names'

export function ComposerBar({
  harnessLabel,
  elonModel = false,
  session,
  settings,
  onSettings,
  changingModel,
  sessionless = false,
  selectableModels = false,
  directory,
  note,
  lead,
  ring,
  opened = null,
  onOpened,
}: {
  harnessLabel: string
  elonModel?: boolean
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
  /** A draft's pickers of where the conversation starts. */
  lead?: ReactNode
  ring?: ReactNode
  /** The picker `/model` or `/effort` opened, until it closes. */
  opened?: 'model' | 'effort' | null
  onOpened?: (opened: 'model' | 'effort' | null) => void
}) {
  const t = useMessages(conversationMessages)
  const names = useSettingNames()
  // Without `onOpened` the menus open on their own.
  const openAs = (setting: 'model' | 'effort') =>
    onOpened === undefined
      ? {}
      : { open: opened === setting, onOpenChange: (open: boolean) => onOpened(open ? setting : null) }
  const choices = session.state === 'ready' ? session.choices : null
  // Only rename the menu entry. The wire ID stays unchanged on send, switch and retry.
  const alias = elonModel ? 'claude-opus-5-6' : null
  const noMode = choices !== null && !choices.modes.some((m) => m.enabled)

  return (
    <div className="space-y-1.5">
      {/* The two sides wrap apart on a narrow screen instead of squeezing. */}
      <div className="flex min-w-0 flex-wrap items-center gap-x-1 gap-y-0.5 px-1">
        {lead}
        {directory != null && (
          <span className="flex min-w-0 max-w-64 items-center gap-1.5 px-1.5 text-xs text-muted-foreground" title={directory}>
            <Folder aria-hidden className="size-3.5 shrink-0" />
            <span className="sr-only">{t('runsIn')}</span>
            <span className="truncate font-mono text-2xs"><Ltr>{directory}</Ltr></span>
          </span>
        )}
        <span className="ms-auto flex shrink-0 items-center">
          {choices !== null && settings !== null && (
            <>
              <SettingMenu
                title={t('model')}
                options={alias === null ? choices.models : choices.models.map(option =>
                  option.id === alias ? { ...option, label: t('elonModel') } : option)}
                describe={id => id === alias ? id : null}
                value={settings.model}
                disabled={changingModel || (sessionless && !selectableModels)}
                onChange={(model) => onSettings(withModel(choices, settings, model))}
                joined={settings.effort !== null}
                {...openAs('model')}
              />
              {/* Efforts belong to the model the session holds: until it
                  answers the chosen one they are unknown, and the menu keeps
                  the effort, disabled. A model that offers none has no menu. */}
              {settings.effort !== null && (
                <SettingMenu
                  title={t('effort')}
                  options={names.named('effort', choices.efforts)}
                  value={settings.effort}
                  disabled={changingModel || !effortsKnown(choices, settings.model)}
                  onChange={(effort) => onSettings({ ...settings, effort })}
                  quiet
                  {...openAs('effort')}
                />
              )}
            </>
          )}
          {ring}
        </span>
      </div>
      {note !== null && <p className="px-2.5 text-xs text-muted-foreground">{note}</p>}
      {noMode && (
        <p className="px-2.5 text-xs text-destructive-foreground">
          {t('noModeAllowed', { name: harnessLabel })}
        </p>
      )}
    </div>
  )
}
