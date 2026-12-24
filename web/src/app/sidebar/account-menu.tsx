// One job: the person's menu at the foot of the sidebar — their settings,
// language and help, over the page they are on.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import {
  ArrowRightLeft, Bot, Braces, ChevronsUpDown, CircleHelp, CircleUserRound, Gauge, Globe, KeyRound,
  MonitorSmartphone, Plug, Settings,
} from 'lucide-react'
import { useRef, useState } from 'react'
import { type Attempt, attemptFor } from '@/api/command-id'
import { harnessesQuery } from '@/api/harnesses'
import { personQuery, savePerson, savePersonAnswer } from '@/api/person'
import { useOpenSettings } from '@/app/navigation'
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

const SHORTCUTS = [
  ['shortcutEverything', 'Ctrl+K'],
  ['shortcutSidebar', 'Ctrl+B'],
  ['shortcutPanel', 'Ctrl+Alt+B'],
  ['shortcutSettings', 'Ctrl+,'],
  ['shortcutPhotos', 'Ctrl+U'],
  ['shortcutSend', 'Enter'],
  ['shortcutLine', 'Shift+Enter'],
  ['shortcutCommands', '/'],
] as const

export function AccountMenu({ workspace, onSwitch }: { workspace: Workspace; onSwitch: (next: Workspace) => void }) {
  const t = useMessages(sidebarMessages)
  const other = workspace === 'aylul' ? 'shadows' : 'aylul'
  const foot = useRef<HTMLDivElement>(null)
  const { locale } = useLocale()
  const person = useQuery(personQuery).data
  const openSettings = useOpenSettings()
  const language = useLanguage()
  // The dialog takes the focus itself; the menu's own return would race it.
  const leaving = useRef(false)
  const open = (section: 'account' | 'general' | 'providers' | 'usage' | 'agents' | 'external-agents' | 'code') => {
    leaving.current = true
    openSettings(section)
  }
  const name = person?.name?.trim() || t('you')
  return (
    <div ref={foot}>
      <DropdownMenu onOpenChange={(shown) => { if (shown) leaving.current = false }}>
        <DropdownMenuTrigger
          data-settings-trigger
          aria-label={t('accountMenu')}
          className="flex h-10 w-full min-w-0 items-center gap-2.5 rounded-lg px-2 text-start text-sm text-sidebar-foreground outline-none hover:bg-foreground/6 focus-visible:ring-2 focus-visible:ring-ring/60 data-popup-open:bg-foreground/6"
        >
          <span aria-hidden className="grid size-6 shrink-0 place-items-center rounded-full bg-foreground/85 text-xs font-semibold text-background">
            {person?.name?.trim() ? [...person.name.trim()][0]?.toUpperCase() : <CircleUserRound className="size-4" />}
          </span>
          <span dir="auto" className="min-w-0 flex-1 truncate text-start">{name}</span>
          <ChevronsUpDown aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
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
              <Settings aria-hidden />{t('settings')}<Shortcut>Ctrl+,</Shortcut>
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
            <DropdownMenuSub>
              <DropdownMenuSubTrigger><CircleHelp aria-hidden />{t('help')}</DropdownMenuSubTrigger>
              <DropdownMenuContent side="inline-end" alignOffset={-6} className="w-72 max-w-[calc(100vw-1rem)]">
                <DropdownMenuGroup>
                  <DropdownMenuLabel>{t('shortcuts')}</DropdownMenuLabel>
                  {SHORTCUTS.map(([label, keys]) => (
                    <p key={label} className="flex items-center gap-3 px-2 py-1.5 text-sm">{t(label)}<Shortcut>{keys}</Shortcut></p>
                  ))}
                </DropdownMenuGroup>
              </DropdownMenuContent>
            </DropdownMenuSub>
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
