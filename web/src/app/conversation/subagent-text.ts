
import type { SubagentCard } from '@/stream'
import { activityMessages } from './activity-messages'
import { inEnglish, type Say } from './say'

type Key = keyof (typeof activityMessages)['en']
const english = inEnglish(activityMessages)

/** `13665` → `14s`, `252000` → `4m 12s`. */
export function duration(ms: number, say: Say<Key> = english): string {
  const s = Math.round(ms / 1000)
  return s < 60 ? say('secondsShort', { s }) : say('minutesShort', { m: Math.floor(s / 60), s: s % 60 })
}

/** `43119` → `43k`, `950` → `950`. */
function tokens(n: number): string {
  return n < 1000 ? `${n}` : `${Math.round(n / 1000)}k`
}

/** `claude-sonnet-5-5` → `Sonnet 5.5`; `sonnet` → `Sonnet`. */
export function modelName(model: string): string {
  const found = /^(?:claude-)?([a-z]+)(?:-(\d+)(?:-(\d+))?)?/.exec(model)
  if (found === null) return model
  const [, family, major, minor] = found
  const name = family.charAt(0).toUpperCase() + family.slice(1)
  return [name, [major, minor].filter(Boolean).join('.')].filter(Boolean).join(' ')
}

/** What the card says under its task: its numbers, each only when reported. */
export function numbers(card: SubagentCard, say: Say<Key> = english): string {
  const steps = card.toolCount ?? card.steps.length
  return [
    card.durationMs === null ? null : duration(card.durationMs, say),
    card.tokens === null ? null : say('tokens', { n: tokens(card.tokens) }),
    steps === 0 ? null : steps === 1 ? say('toolsOne') : say('toolsMany', { n: steps }),
  ]
    .filter((part) => part !== null)
    .join(' · ')
}
