import { desktopMessages } from './program-messages'
// One job: starting without typed paths. What is on this machine, what is missing with the command
// that installs it, and one button.
import { cn } from 'cn'
import { Check, CircleDashed, Download, Loader2, X } from 'lucide-react'
import { useEffect, useState } from 'react'
import { foundPrograms, installAdapter, startWithFoundPrograms, type FoundPrograms } from '@/desktop/startup'
import { Button } from '@/components/ui/button'

const PROBLEMS: Partial<Record<string, keyof typeof desktopMessages.en>> = {
  core_programs_missing: 'somethingIsStillMissingInstallIt',
  adapter_npm_missing: 'npmMissing',
  adapter_install_failed: 'theAdapterCouldNotBeInstalled',
}

export function FoundProgramsCard({ running }: { running: boolean }) {
  const t = (key: keyof typeof desktopMessages.en) => desktopMessages[document.documentElement.lang === 'ar' ? 'ar' : 'en'][key]
  const [found, setFound] = useState<FoundPrograms | null>(null)
  const [busy, setBusy] = useState<'look' | 'install' | 'start' | null>('look')
  const [problem, setProblem] = useState<string | null>(null)
  useEffect(() => {
    let left = false
    void foundPrograms().then(next => { if (!left) setFound(next) }).catch(() => { if (!left) setProblem('unknown') })
      .finally(() => { if (!left) setBusy(null) })
    return () => { left = true }
  }, [])
  const run = async (kind: 'look' | 'install' | 'start', work: () => Promise<FoundPrograms | void>) => {
    setBusy(kind)
    setProblem(null)
    try {
      const next = await work()
      if (next !== undefined) setFound(next)
    } catch (reason) { setProblem(String(reason)) } finally { setBusy(null) }
  }
  const missing = found?.programs.filter(program => program.required && program.path === null) ?? []
  const adapterOnly = missing.length > 0 && missing.every(program => program.id === 'adapter')
  return (
    <section aria-label={t('programsOnThisComputer')} className="overflow-hidden rounded-2xl border border-border bg-card/60">
      <ul className="divide-y divide-border/60">
        {found === null && <li className="flex items-center gap-2 p-4 text-sm text-muted-foreground"><Loader2 className="size-4 animate-spin" aria-hidden /> {t('lookingForTheProgramsShadowsUses')}</li>}
        {found?.programs.map(program => (
          <li key={program.id} className="flex items-start gap-3 px-4 py-3">
            <span className={cn('mt-0.5 grid size-5 shrink-0 place-items-center rounded-full', program.path !== null ? 'bg-success/15 text-success' : program.required ? 'bg-destructive/15 text-destructive-foreground' : 'bg-muted text-muted-foreground')}>
              {program.path !== null ? <Check className="size-3" aria-hidden /> : program.required ? <X className="size-3" aria-hidden /> : <CircleDashed className="size-3" aria-hidden />}
            </span>
            <div className="min-w-0 flex-1 space-y-0.5">
              <p className="text-sm font-medium first-letter:uppercase">{program.name}
                {program.version !== null && <span className="ms-2 text-xs font-normal text-muted-foreground">{program.version}</span>}
                {!program.required && program.path === null && <span className="ms-2 text-xs font-normal text-muted-foreground">{t('optional')}</span>}</p>
              {program.path !== null
                ? <p dir="ltr" className="truncate font-mono text-xs text-muted-foreground" title={program.path}>{program.path}</p>
                : program.id === 'adapter'
                  ? <p className="text-xs text-muted-foreground">{t('aSmallPackageThatLetsShadows')}</p>
                  : <Install command={program.install} />}
              {program.id === 'codex' && program.path !== null && !found.codexSignedIn && (
                <p className="text-xs text-muted-foreground">{t('optionalSignItInForShadows')} <code>CODEX_HOME</code> {t('to')} <code className="break-all select-all">{found.codexHome}</code> {t('andRun')} <code>codex login</code>.</p>
              )}
            </div>
            {program.id === 'adapter' && program.path === null && (
              <Button size="sm" variant="outline" disabled={busy !== null || !adapterOnly && missing.some(other => other.id === 'node')}
                onClick={() => void run('install', installAdapter)}>
                {busy === 'install' ? <Loader2 className="animate-spin" aria-hidden /> : <Download aria-hidden />} {busy === 'install' ? t('installing') : t('install')}
              </Button>
            )}
          </li>
        ))}
      </ul>
      {problem !== null && <p role="alert" className="border-t border-border/60 px-4 py-2 text-sm text-destructive-foreground">{PROBLEMS[problem] ? t(PROBLEMS[problem]) : t('shadowsCouldNotLookAtThis')}</p>}
      <div className="flex items-center gap-2 border-t border-border/60 p-3">
        <Button disabled={busy !== null || found === null || missing.length > 0} onClick={() => void run('start', startWithFoundPrograms)}>
          {busy === 'start' && <Loader2 className="animate-spin" aria-hidden />} {running ? t('useThesePrograms') : t('startShadows')}
        </Button>
        <Button variant="ghost" disabled={busy !== null} onClick={() => void run('look', foundPrograms)}>{t('lookAgain')}</Button>
      </div>
    </section>
  )
}

function Install({ command }: { command: string }) {
  const t = (key: keyof typeof desktopMessages.en) => desktopMessages[document.documentElement.lang === 'ar' ? 'ar' : 'en'][key]
  return <p className="text-xs text-muted-foreground">{t('notFound')} <code dir="ltr" className="rounded bg-muted px-1 py-0.5 font-mono break-all text-foreground select-all">{command}</code></p>
}
