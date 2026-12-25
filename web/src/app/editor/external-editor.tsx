// One job: the way from a file here to the same line in the person's own editor.
import { ChevronDown, SquareArrowOutUpRight } from 'lucide-react'
import { Button, buttonVariants } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuLabel, DropdownMenuLinkItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Ltr, useMessages } from '@/i18n'
import { chooseEditor, editorLink, EDITORS, useChosenEditor } from './external-editors'
import { editorMessages } from './messages'

/** One press once an editor was chosen; the arrow beside it chooses another. */
export function ExternalEditor({ directory, path, line }: { directory: string; path: string; line: number }) {
  const t = useMessages(editorMessages)
  const id = useChosenEditor()
  const chosen = EDITORS.find(editor => editor.id === id)
  const label = chosen === undefined ? t('openOutside') : t('openIn', { editor: chosen.name })
  return (
    <span className="flex shrink-0 items-center">
      {chosen !== undefined && <a href={editorLink(chosen.id, directory, path, line)} aria-label={label} title={label}
        className={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}><SquareArrowOutUpRight aria-hidden className="rtl:-scale-x-100" /></a>}
      <DropdownMenu>
        <DropdownMenuTrigger render={<Button variant="ghost" size={chosen === undefined ? 'icon-sm' : 'icon-xs'}
          aria-label={chosen === undefined ? label : t('otherEditor')} title={chosen === undefined ? label : t('otherEditor')}
          className={chosen === undefined ? undefined : 'w-4'} />}>
          {chosen === undefined ? <SquareArrowOutUpRight aria-hidden className="rtl:-scale-x-100" /> : <ChevronDown aria-hidden />}
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="max-w-64">
          <DropdownMenuGroup>
            <DropdownMenuLabel>{t('chooseEditor')}</DropdownMenuLabel>
            {EDITORS.map(editor => (
              <DropdownMenuLinkItem key={editor.id} href={editorLink(editor.id, directory, path, line)} onClick={() => chooseEditor(editor.id)}>
                <Ltr>{editor.name}</Ltr>
              </DropdownMenuLinkItem>
            ))}
          </DropdownMenuGroup>
        </DropdownMenuContent>
      </DropdownMenu>
    </span>
  )
}
