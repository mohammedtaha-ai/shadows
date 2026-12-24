// One job: finding a node by its name.

import { Search } from 'lucide-react'
import { useEffect, useId, useRef, useState } from 'react'
import { search, type Model } from './model'
import { StateDot } from './state-dot'
import { useMessages } from '@/i18n'
import { galaxyMessages } from './messages'
import { useGalaxyWords } from './words'

export function Finder({ model, onPick }: { model: Model; onPick: (id: string) => void }) {
  const words = useGalaxyWords()
  const t = useMessages(galaxyMessages)
  const [query, setQuery] = useState('')
  const [open, setOpen] = useState(false)
  const [at, setAt] = useState(0)
  const input = useRef<HTMLInputElement>(null)
  const list = useId()
  const found = search(model, query)
  const shown = open && query.trim() !== ''

  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const typing = (event.target as HTMLElement | null)?.closest('input, textarea, [contenteditable="true"]')
      if (event.key === '/' && !typing) {
        event.preventDefault()
        input.current?.focus()
      }
    }
    window.addEventListener('keydown', press)
    return () => window.removeEventListener('keydown', press)
  }, [])

  const pick = (id: string) => {
    onPick(id)
    setQuery('')
    setOpen(false)
    input.current?.blur()
  }

  return (
    <div className="relative min-w-0 flex-1 sm:w-64 sm:flex-none">
      <Search aria-hidden className="pointer-events-none absolute top-1/2 start-2.5 size-3.5 -translate-y-1/2 text-faint-foreground" />
      <input
        ref={input} type="search" dir="auto" value={query} placeholder={t('findPlaceholder')} aria-label={t('find')}
        role="combobox" aria-expanded={shown} aria-controls={list} aria-autocomplete="list"
        aria-activedescendant={shown && found[at] ? `${list}-${at}` : undefined}
        onChange={e => { setQuery(e.target.value); setOpen(true); setAt(0) }}
        onFocus={() => setOpen(true)}
        onBlur={() => setOpen(false)}
        onKeyDown={e => {
          if (e.key === 'ArrowDown') { e.preventDefault(); setAt(i => Math.min(i + 1, found.length - 1)) }
          else if (e.key === 'ArrowUp') { e.preventDefault(); setAt(i => Math.max(i - 1, 0)) }
          else if (e.key === 'Enter' && found[at]) pick(found[at].id)
          else if (e.key === 'Escape') { e.stopPropagation(); setQuery(''); input.current?.blur() }
        }}
        className="h-8 w-full rounded-xl border border-border bg-card/80 pe-2 ps-8 text-xs text-foreground backdrop-blur-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
      />
      {shown && (
        <ul id={list} role="listbox" className="surface-panel absolute top-full end-0 z-30 mt-1 w-full min-w-64 rounded-xl p-1 text-xs">
          {found.length === 0 && <li className="px-2 py-1.5 text-muted-foreground">{t('nothingNamed')}</li>}
          {found.map((node, i) => (
            <li key={node.id} id={`${list}-${i}`} role="option" aria-selected={i === at}
              onMouseDown={e => { e.preventDefault(); pick(node.id) }} onMouseEnter={() => setAt(i)}
              className={`flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 ${i === at ? 'bg-accent-line/15' : ''}`}>
              <StateDot state={node.state} />
              <span className="min-w-0 flex-1 truncate"><bdi>{node.title}</bdi></span>
              <span className="text-2xs text-faint-foreground">{words.kind(node.kind)}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
