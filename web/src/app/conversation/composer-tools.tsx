// One job: the tools inside the message box — what a message can add, and the
// mode it runs in.

import { useQuery } from '@tanstack/react-query'
import { Plus } from 'lucide-react'
import { type RefObject, useRef } from 'react'
import { harnessesQuery, modeDescription, policyOf } from '@/api/harnesses'
import type { TurnSettings } from '@/api/sessions'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { conversationMessages } from './conversation-messages'
import { SettingMenu } from './setting-menu'
import type { SessionView } from './use-session'
import { useSettingNames } from '@/app/setting-names'

export function ComposerTools({
  harness,
  harnessLabel,
  session,
  settings,
  onSettings,
  changing,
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
  changing: boolean
  onSlashCommands: () => void
  onPlugins?: () => void
  onPhotos: () => void
  imageReason: string | null
  messageBox: RefObject<HTMLTextAreaElement | null>
}) {
  const t = useMessages(conversationMessages)
  const names = useSettingNames()
  const openingPlugins = useRef(false)
  const choices = session.state === 'ready' ? session.choices : null
  const policy = policyOf(useQuery(harnessesQuery).data, harness)

  return (
    <>
      <DropdownMenu onOpenChange={(open) => { if (open) openingPlugins.current = false }}>
        <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label={t('add')} />}>
          <Plus aria-hidden className="size-4.5" />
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
        <span className="px-1.5 text-xs text-muted-foreground">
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
        <SettingMenu
          title={t('mode')}
          options={names.named('mode', choices.modes)}
          value={settings.mode}
          disabled={changing}
          describe={(mode) => {
            const about = modeDescription(policy, mode)
            return about === null ? null : names.name('modeAbout', mode, about)
          }}
          onChange={(mode) => onSettings({ ...settings, mode })}
          quiet
        />
      )}
    </>
  )
}
