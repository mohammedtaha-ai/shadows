import { Search, X } from 'lucide-react'
import { useEffect, useState } from 'react'
import { useMessages } from '@/i18n'
import { extensionMessages } from './messages'

const DEBOUNCE_MS = 250
const MAX_QUERY = 160

/** A search box that reports the typed text once typing pauses, and follows the page when it is cleared elsewhere. */
export function CatalogSearch({ value, label, placeholder, onChange }: { value: string; label: string; placeholder: string; onChange: (q: string) => void }) {
  const t = useMessages(extensionMessages)
  const [typed, setTyped] = useState(value)
  const [seen, setSeen] = useState(value)
  if (value !== seen) {
    setSeen(value)
    setTyped(value)
  }
  useEffect(() => {
    if (typed.trim() === value.trim()) return
    const timer = setTimeout(() => onChange(typed), DEBOUNCE_MS)
    return () => clearTimeout(timer)
  }, [typed, value, onChange])

  return (
    <div className="relative flex items-center">
      <Search aria-hidden className="pointer-events-none absolute start-[13px] size-4 text-faint-foreground" />
      <input
        type="search"
        dir="auto"
        value={typed}
        maxLength={MAX_QUERY}
        aria-label={label}
        placeholder={placeholder}
        onChange={event => setTyped(event.target.value)}
        className="h-[39px] w-full [&::-webkit-search-cancel-button]:appearance-none rounded-[11px] border border-border bg-card pe-9 ps-[38px] text-[13px] outline-none placeholder:text-faint-foreground focus-visible:border-accent-line focus-visible:ring-3 focus-visible:ring-ring/50 pointer-coarse:text-base"
      />
      {typed !== '' && (
        <button
          type="button"
          aria-label={t('clearSearchLabel')}
          onClick={() => { setTyped(''); onChange('') }}
          className="absolute end-2 rounded p-1 text-faint-foreground hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
        >
          <X aria-hidden className="size-3.5" />
        </button>
      )}
    </div>
  )
}
