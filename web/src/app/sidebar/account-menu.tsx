// One job: the person's menu at the foot of the sidebar — their settings,
// language and help, over the page they are on.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import {
  ArrowRightLeft, Bot, Braces, ChevronsUpDown, CircleUserRound, Gauge, Globe, Keyboard, KeyRound,
  MonitorSmartphone, Plug, Settings,
} from 'lucide-react'
import { useId, useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { harnessesQuery } from '@/api/harnesses'
import { personQuery, savePerson, savePersonAnswer } from '@/api/person'
import { useOpenSettings } from '@/app/navigation'
import { KEYS, shortcutMessages, useShortcutActions } from '@/app/shortcuts'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuLinkItem,
  DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuSub, DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { type Locale, Ltr, useLocale, useMessages } from '@/i18n'
import { ErrorLine } from '../error-line'
import { sidebarMessages } from './messages'
import { usageNote } from './usage-note'
import type { Workspace } from './workspace'

export function AccountMenu({ workspace, onSwitch }: { workspace: Workspace; onSwitch: (next: Workspace) => void }) {
  const t = useMessages(sidebarMessages)
  const other = workspace === 'aylul' ? 'shadows' : 'aylul'
  const foot = useRef<HTMLDivElement>(null)
  const { locale } = useLocale()
  const person = useQuery(personQuery).data
  const openSettings = useOpenSettings()
  const shortcuts = useShortcutActions()
  const named = useMessages(shortcutMessages)
  const language = useLanguage()
  // The dialog takes the focus itself; the menu's own return would race it.
  const leaving = useRef(false)
  const open = (section: 'account' | 'general' | 'providers' | 'usage' | 'agents' | 'external-agents' | 'code') => {
    leaving.current = true
    openSettings(section)
  }
  const name = person?.name?.trim() || t('you')
  const triggerId = useId()
  return (
    <div ref={foot}>
      <DropdownMenu onOpenChange={(shown) => { if (shown) leaving.current = false }}>
        <DropdownMenuTrigger
          data-settings-trigger
          id={triggerId}
          aria-labelledby={`${triggerId}-name ${triggerId}`}
          aria-label={t('accountMenu')}
          className="flex h-10 w-full min-w-0 items-center gap-2.5 rounded-lg px-2 text-start text-sm text-sidebar-foreground outline-none hover:bg-foreground/6 focus-visible:ring-2 focus-visible:ring-ring/60 data-popup-open:bg-foreground/6"
        >
          <span aria-hidden data-initial={person?.name?.trim() ? [...name][0]?.toUpperCase() : undefined}
            className="grid size-6 shrink-0 place-items-center rounded-full bg-foreground/85 text-xs font-semibold text-background data-[initial]:before:content-[attr(data-initial)]">
            {!person?.name?.trim() && <CircleUserRound className="size-4" />}
          </span>
          <span id={`${triggerId}-name`} dir="auto" className="min-w-0 truncate">{name}</span>
          <ChevronsUpDown aria-hidden className="ms-auto size-3.5 shrink-0 text-muted-foreground" />
        </DropdownMenuTrigger>
        {/* It rises from the window's foot over its own button, as wide as the pane and a little past it. */}
        <DropdownMenuContent
          side="top"
          align="start"
          anchor={() => foot.current?.closest('footer') ?? foot.current}
          sideOffset={({ anchor }) => -anchor.height}
          alignOffset={8}
          collisionPadding={0}
          collisionAvoidance={{ side: 'shift', align: 'shift' }}
          className="w-[17.375rem] max-w-[calc(100vw-1rem)] [&_[data-slot=dropdown-menu-separator]]:mx-2.5 [&_[data-slot=dropdown-menu-separator]]:my-[4.5px] [&_[role^=menuitem]]:h-[1.79rem] [&_[role^=menuitem]]:gap-2.5 [&_[role^=menuitem]]:rounded-lg [&_[role^=menuitem]]:px-2.5 [&_[role^=menuitem]]:py-0 [&_[role^=menuitem]>svg:first-child]:size-4.25"
          finalFocus={() => !leaving.current}
        >
          <DropdownMenuGroup>
            <DropdownMenuLabel className="flex h-[1.79rem] items-center px-2.5 py-0 text-sm font-semibold"><bdi className="truncate">{name}</bdi></DropdownMenuLabel>
            <DropdownMenuItem onClick={() => open('general')}>
              <Settings aria-hidden />{t('settings')}<Shortcut>{KEYS.settings}</Shortcut>
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => open('account')}>
              <CircleUserRound aria-hidden />{t('profile')}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => open('usage')}>
              <Gauge aria-hidden />{t('usage')}<UsageNote />
            </DropdownMenuItem>
            <DropdownMenuSub>
              <DropdownMenuSubTrigger><Globe aria-hidden />{t('language')}</DropdownMenuSubTrigger>
              <DropdownMenuContent side="inline-end" alignOffset={-6}>
                <DropdownMenuRadioGroup value={locale} onValueChange={(next: Locale) => { if (next !== locale) language.choose(next) }}>
                  <DropdownMenuRadioItem value="ar" disabled={person === undefined}><span lang="ar" dir="rtl">{t('arabic')}</span></DropdownMenuRadioItem>
                  <DropdownMenuRadioItem value="en" disabled={person === undefined}><span lang="en" dir="ltr">{t('english')}</span></DropdownMenuRadioItem>
                </DropdownMenuRadioGroup>
              </DropdownMenuContent>
            </DropdownMenuSub>
            <DropdownMenuItem onClick={() => { leaving.current = true; shortcuts.list() }}>
              <Keyboard aria-hidden />{named('title')}<Shortcut>{KEYS.list}</Shortcut>
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => open('agents')}>
              <Bot aria-hidden />{t('aylulAgents')}
            </DropdownMenuItem>
          </DropdownMenuGroup>
          <DropdownMenuSeparator />
          <DropdownMenuItem onClick={() => open('external-agents')}>
            <MonitorSmartphone aria-hidden />{t('externalAgents')}
          </DropdownMenuItem>
          <DropdownMenuLinkItem render={<Link to="/extensions" />}>
            <Plug aria-hidden />{t('getPlugins')}
          </DropdownMenuLinkItem>
          <DropdownMenuItem onClick={() => open('code')}>
            <Braces aria-hidden />{t('codeTools')}
          </DropdownMenuItem>
          <DropdownMenuItem onClick={() => open('providers')}>
            <KeyRound aria-hidden />{t('providersKeys')}
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem onClick={() => onSwitch(other)}>
            <ArrowRightLeft aria-hidden />{t('switchTo', { name: other === 'aylul' ? 'AYLUL' : 'Shadows' })}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {language.error !== null && <div className="px-2"><ErrorLine error={language.error} /></div>}
    </div>
  )
}

function Shortcut({ children }: { children: string }) {
  return <span className="ms-auto text-xs text-muted-foreground"><Ltr>{children}</Ltr></span>
}

/** Read when the menu opens; without a reported limit the row stands alone. */
function UsageNote() {
  const t = useMessages(sidebarMessages)
  const { locale } = useLocale()
  const [now] = useState(() => Date.now() / 1000)
  const harnesses = useQuery(harnessesQuery).data
  const note = harnesses === undefined ? null : usageNote(harnesses, now, locale)
  if (note === null) return null
  return <span title={note.label} className="ms-auto text-xs text-muted-foreground">{t('usageLine', { percent: note.percent, when: note.when })}</span>
}

/** Saves the language and shows it at once; a refused save puts the saved one back. */
function useLanguage() {
  const client = useQueryClient()
  const { preview } = useLocale()
  const attempt = useRef<Attempt | null>(null)
  const save = useMutation({
    retry: false,
    mutationFn: (language: Locale) => {
      attempt.current = attemptFor(attempt.current, { language })
      return savePerson(attempt.current.commandId, { language })
    },
    onSuccess: async (person) => {
      attempt.current = null
      await savePersonAnswer(client, person)
    },
    onSettled: () => preview(null),
  })
  return {
    error: save.error,
    choose: (language: Locale) => {
      if (save.isPending) return
      preview(language)
      save.mutate(language)
    },
  }
}
