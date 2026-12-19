// One job: the development page that plays NYLRA's seven activity poses on their own,
// with one clock the person can pause, seek and speed up. It reads no daemon data.

import { useEffect, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import './src/index.css'
import { ActivityMark } from '@/app/activity-mark'
import { durationMs, type ActivityState } from '@/app/activity-motion'

const STATES: readonly { state: ActivityState; label: string; said: string }[] = [
  { state: 'thinking', label: 'التفكير', said: 'أفكّر في طلبك' },
  { state: 'tool', label: 'الأدوات', said: 'أشغّل الأداة' },
  { state: 'writing', label: 'الكتابة', said: 'أكتب خطة التنفيذ' },
  { state: 'completed', label: 'الإنجاز', said: 'اكتمل التنفيذ' },
  { state: 'waiting', label: 'انتظار الموافقة', said: 'بانتظار موافقتك' },
  { state: 'error', label: 'الخطأ', said: 'تعذّر التنفيذ' },
  { state: 'idle', label: 'السكون', said: 'جاهز' },
]
const SPEEDS = [1.25, 1.5, 2, 1] as const
const PLAN = ['مراجعة مصادر بيانات الشبكة', 'تحديد مؤشرات الأداء والتنبيهات', 'اختبار التقرير على بيانات فعلية']
const WRITING_SECONDS = 9.8
const clamp = (x: number) => Math.min(1, Math.max(0, x))

/** The demo plan lines the pen writes; they exist only on this page, never in a conversation. */
function writtenLines(state: ActivityState, progress: number): string[] {
  if (state === 'completed') return PLAN
  if (state !== 'writing') return PLAN.map(() => '')
  const u = clamp((progress * WRITING_SECONDS - 2.4) / 4.7)
  return PLAN.map((line, i) => line.slice(0, Math.ceil(clamp(u * 3 - i) * line.length)))
}

export function ActivityStudio(): React.JSX.Element {
  const reduced = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches
  const [state, setState] = useState<ActivityState>('thinking')
  const [speedIndex, setSpeedIndex] = useState(0)
  const [progress, setProgress] = useState(reduced ? 0.5 : 0)
  const [paused, setPaused] = useState(reduced)
  const [compact, setCompact] = useState(false)
  const [light, setLight] = useState(false)
  const speed = SPEEDS[speedIndex]!
  const length = durationMs(state, speed)
  const moving = !paused && state !== 'idle'

  // The one clock: it moves the progress and nothing else, and keeps it when the speed changes.
  const last = useRef(0)
  useEffect(() => {
    if (!moving) return
    last.current = performance.now()
    let frame = requestAnimationFrame(function tick(now) {
      const dt = Math.min(60, now - last.current)
      last.current = now
      setProgress((p) => (p + dt / length) % 1)
      frame = requestAnimationFrame(tick)
    })
    return () => cancelAnimationFrame(frame)
  }, [moving, length])

  useEffect(() => {
    document.documentElement.dataset.theme = light ? 'light' : 'dark'
    document.documentElement.classList.toggle('dark', !light)
  }, [light])

  const choose = (next: ActivityState) => { setState(next); setProgress(reduced ? 0.5 : 0); setPaused(reduced && next !== 'idle') }
  const lines = writtenLines(state, progress)
  const said = STATES.find((s) => s.state === state)!.said
  const button = 'min-h-9 rounded-full border border-border px-3 text-sm text-muted-foreground hover:bg-accent focus-visible:outline focus-visible:outline-ring aria-pressed:bg-accent aria-pressed:text-accent-foreground'

  return (
    <main className="mx-auto flex min-h-dvh max-w-xl flex-col gap-5 bg-background p-6 text-foreground">
      <header className="flex items-center justify-between">
        <h1 className="text-sm font-semibold tracking-wide">NYLRA activity motion</h1>
        <span className="flex gap-2">
          <button type="button" className={button} onClick={() => setCompact((v) => !v)}>{compact ? 'Enlarge' : '33 px'}</button>
          <button type="button" className={button} aria-pressed={light} onClick={() => setLight((v) => !v)}>{light ? 'Light' : 'Dark'}</button>
        </span>
      </header>
      <section aria-label="Preview" className="flex min-h-64 items-center justify-center rounded-2xl border border-border bg-card">
        <ActivityMark state={state} size={compact ? 33 : 240} speed={speed} progress={state === 'idle' ? undefined : progress} mode="preview" />
      </section>
      <p dir="rtl" role="status" className="min-h-6 text-center text-sm">{said}</p>
      {(state === 'writing' || state === 'completed') && (
        <ol dir="rtl" aria-label="Demo plan" className="mx-auto w-full max-w-md space-y-2 rounded-xl border border-border bg-card p-4 text-sm">
          {PLAN.map((_, i) => <li key={i} className="min-h-6">{lines[i]}</li>)}
        </ol>
      )}
      <nav dir="rtl" aria-label="State" className="flex flex-wrap justify-center gap-1">
        {STATES.map(({ state: s, label }, i) => (
          <button
            key={s} type="button" aria-pressed={state === s} className={button} onClick={() => choose(s)}
            onKeyDown={(event) => {
              const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0
              if (step !== 0) choose(STATES[(i + step + STATES.length) % STATES.length]!.state)
            }}
          >{label}</button>
        ))}
      </nav>
      {state !== 'idle' && (
        <div className="flex items-center gap-2 border-t border-border pt-3">
          <button type="button" className={button} onClick={() => setPaused((v) => !v)}>{paused ? 'Play' : 'Pause'}</button>
          <input
            type="range" min={0} max={1000} value={Math.round(progress * 1000)} aria-label="Position" className="flex-1 accent-primary"
            onChange={(event) => { setPaused(true); setProgress(Number(event.target.value) / 1000) }}
          />
          <button type="button" className={button} aria-label="Speed" onClick={() => setSpeedIndex((v) => (v + 1) % SPEEDS.length)}>{`${speed}×`}</button>
          <button type="button" className={button} onClick={() => { setProgress(0); setPaused(false) }}>Replay</button>
        </div>
      )}
    </main>
  )
}

const root = typeof document === 'undefined' ? null : document.getElementById('root')
if (import.meta.env.DEV && root !== null) createRoot(root).render(<ActivityStudio />)
