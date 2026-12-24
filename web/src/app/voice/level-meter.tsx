// One job: showing how loud the microphone hears.

const BARS = [0.45, 0.7, 1, 0.8, 0.55]

export function LevelMeter({ level }: { level: number }) {
  // Speech sits low on a linear scale; the root lifts it into view.
  const shown = Math.min(1, Math.sqrt(level) * 2)
  return (
    <span aria-hidden className="flex h-5 items-center gap-0.5">
      {BARS.map((weight, index) => (
        <span key={index} className="w-1 rounded-full bg-accent-line transition-[height] duration-75 motion-reduce:transition-none"
          style={{ height: `${Math.round(20 + 80 * shown * weight)}%` }} />
      ))}
    </span>
  )
}
