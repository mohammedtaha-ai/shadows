import { Search, X } from 'lucide-react'
import { useEffect, useState } from 'react'

const DEBOUNCE_MS = 250
const MAX_QUERY = 160

/** A search box that reports the typed text once typing pauses, and follows the page when it is cleared elsewhere. */
export function CatalogSearch({ value, label, onChange }: { value: string; label: string; onChange: (q: string) => void }) {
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
      <Search aria-hidden className="pointer-events-none absolute left-3 size-4 text-faint-foreground" />
      <input
        type="search"
        dir="auto"
        value={typed}
        maxLength={MAX_QUERY}
        aria-label={label}
        placeholder="Search by name or description"
        onChange={event => setTyped(event.target.value)}
        className="h-9 w-full rounded-lg border border-input bg-input-background pr-9 pl-9 text-sm outline-none placeholder:text-faint-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"
      />
      {typed !== '' && (
        <button
          type="button"
          aria-label="Clear search"
          onClick={() => { setTyped(''); onChange('') }}
          className="absolute right-2 rounded p-1 text-faint-foreground hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
        >
          <X aria-hidden className="size-3.5" />
        </button>
      )}
    </div>
  )
}
