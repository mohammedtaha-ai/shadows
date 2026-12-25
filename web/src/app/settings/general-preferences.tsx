import { SkeletonContent } from '@/components/ui/skeleton'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { Monitor, Moon, Sun } from 'lucide-react'
import { personQuery, savePerson, savePersonAnswer, type PersonPatch } from '@/api/person'
import { attemptFor, type Attempt } from '@/api/command-id'
import { ErrorLine } from '../error-line'
import { normalizeLocale, useLocale, useMessages } from '@/i18n'
import { settingsMessages } from './messages'

type Preferences = Pick<PersonPatch, 'language' | 'theme'>

const THEMES = [
  { id: 'system' as const, label: 'themeSystem' as const, icon: Monitor },
  { id: 'light' as const, label: 'themeLight' as const, icon: Sun },
  { id: 'dark' as const, label: 'themeDark' as const, icon: Moon },
]

export function GeneralPreferences() {
  const person = useQuery(personQuery)
  const client = useQueryClient()
  const t = useMessages(settingsMessages)
  const { preview } = useLocale()
  const [edited, setEdited] = useState<Partial<Preferences>>({})
  const attempts = useRef<Partial<Record<keyof Preferences, Attempt>>>({})
  const [failures, setFailures] = useState<Partial<Record<keyof Preferences, Error>>>({})
  const queued = useRef<Preferences[]>([])
  const value = { language: person.data?.language ?? null, theme: person.data?.theme ?? 'system', ...edited }

  const save = useMutation({
    retry: false,
    mutationFn: (input: Preferences) => {
      const key = 'theme' in input ? 'theme' : 'language'
      const attempt = attemptFor(attempts.current[key] ?? null, input)
      attempts.current[key] = attempt
      return savePerson(attempt.commandId, input)
    },
    onSuccess: async (answer, input) => {
      await savePersonAnswer(client, answer)
      const key = 'theme' in input ? 'theme' : 'language'
      delete attempts.current[key]
      setFailures(current => { const next = { ...current }; delete next[key]; return next })
      const later = queued.current.slice(1)
      setEdited(current => {
        const next = { ...current }
        // Keep later picks visible while an earlier answer updates the saved record.
        for (const key of ['theme', 'language'] as const) {
          if (key in input && !later.some(pick => key in pick)) delete next[key]
        }
        return next
      })
    },
    onError: (error, input) => {
      // A queued success must not hide another field's failure or discard its retry key.
      const key = 'theme' in input ? 'theme' : 'language'
      setFailures(current => ({ ...current, [key]: error }))
    },
    onSettled: (_answer, error, input) => {
      queued.current.shift()
      const next = queued.current[0]
      if (next) save.mutate(next)
      // The saved record now carries the language; a failed language pick keeps its draft and its preview.
      else if (!(error && 'language' in input)) preview(null)
    },
  })

  function mutateWith(preferences: Partial<Preferences>) {
    if (!person.data) return
    const last = queued.current.at(-1)
    if (last && last.theme === preferences.theme && last.language === preferences.language) return
    const waiting = queued.current.length > 0
    setEdited(current => waiting ? { ...current, ...preferences } : preferences)
    // Serialize one-field patches so the last pick also wins for the same field.
    queued.current.push(preferences)
    if (queued.current.length === 1) save.mutate(preferences)
  }

  function changeTheme(theme: 'system' | 'light' | 'dark') {
    mutateWith({ theme })
  }

  function changeLanguage(language: string | null) {
    preview(normalizeLocale(language))
    mutateWith({ language })
  }

  const unread = person.error && <ErrorLine error={person.error} onRetry={() => void person.refetch()} />
  if (!person.data) return unread || <SkeletonContent label={t('preferencesLoading')} layout="form" />
  const disabled = !person.data

  return (
    <form aria-label={t('preferencesForm')} onSubmit={e => e.preventDefault()} className="space-y-4 rounded-lg border border-border p-4">
      <div className="flex items-center justify-between">
        <h2 className="font-medium">{t('preferencesTitle')}</h2>
        {save.isPending && (
          <span className="text-xs text-muted-foreground motion-safe:animate-pulse">{t('saving')}</span>
        )}
      </div>
      {unread}
      <fieldset disabled={disabled} className="grid gap-5">
        <label className="grid gap-2 text-sm">
          {t('language')}
          <select
            aria-label={t('language')}
            disabled={disabled}
            value={value.language ?? ''}
            className="rounded border border-input bg-background p-2"
            onChange={event => {
              const next = event.target.value
              if (next === '' || next === 'en' || next === 'ar') changeLanguage(next || null)
            }}
          >
            <option value="">{t('languageDefault')}</option>
            <option value="en">{t('languageEnglish')}</option>
            <option value="ar">{t('languageArabic')}</option>
            {value.language && value.language !== 'en' && value.language !== 'ar' && (
              <option value={value.language} disabled>{t('languageSaved', { tag: value.language })}</option>
            )}
          </select>
        </label>

        <div className="grid gap-2">
          <span className="text-sm font-medium">{t('theme')}</span>
          <div role="radiogroup" aria-label={t('theme')} className="flex items-center justify-center gap-7 py-2">
            {THEMES.map(({ id, label: labelKey, icon: Icon }) => {
              const label = t(labelKey)
              const active = value.theme === id
              return (
                <div key={id} className="flex flex-col items-center gap-2">
                  <button
                    type="button"
                    role="radio"
                    aria-checked={active}
                    aria-label={label}
                    disabled={disabled}
                    onClick={() => changeTheme(id)}
                    className={`group relative flex h-12 w-12 items-center justify-center rounded-full transition-all duration-200 cursor-pointer disabled:pointer-events-none disabled:opacity-50 ${
                      active
                        ? 'bg-accent-line/20 text-accent-text border border-accent-line/70 scale-105'
                        : 'bg-foreground/5 hover:bg-foreground/10 border border-input text-muted-foreground hover:text-foreground backdrop-blur-md shadow-[0_4px_20px_rgba(0,0,0,0.15)] motion-safe:hover:-translate-y-0.5 motion-safe:hover:scale-105'
                    }`}
                  >
                    <Icon className="h-5 w-5 pointer-events-none" />
                  </button>
                  <span className={`text-xs ${active ? 'font-medium text-foreground' : 'text-muted-foreground'}`}>
                    {label}
                  </span>
                </div>
              )
            })}
          </div>
        </div>

        {(['theme', 'language'] as const).map(key => failures[key] && <ErrorLine key={key} error={failures[key]} />)}
      </fieldset>
    </form>
  )
}
