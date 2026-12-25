// One job: the page's words for the permission options and reasons that the agents' adapters are known to send.
//
// The names are the Claude adapter's (permissions/options in harness/claude) and Codex's
// (shadows-agent). An option none of these match keeps the words it came with.

import { useMessages } from '@/i18n'
import { conversationMessages } from './conversation-messages'
import { permissionMessages } from './permission-messages'

/** How long an answer holds: this request, the session, the project, or as a new way of working. */
export type Holds = 'once' | 'session' | 'project' | 'mode'

type Own = keyof typeof permissionMessages.en
interface Known { kind: string; name: RegExp; holds: Holds; say: Own | 'allowOnce' | 'rejectOnce' | 'allowAlways' | 'rejectAlways' }

const KNOWN: readonly Known[] = [
  { kind: 'allow_once', name: /^(yes|allow|allow once)$/i, holds: 'once', say: 'allowOnce' },
  { kind: 'allow_once', name: /^yes, enter plan mode$/i, holds: 'once', say: 'enterPlan' },
  { kind: 'allow_once', name: /^yes, manually approve edits$/i, holds: 'once', say: 'startAsking' },
  { kind: 'reject_once', name: /^(no|reject|decline|deny)$/i, holds: 'once', say: 'rejectOnce' },
  { kind: 'reject_once', name: /^no, keep planning$/i, holds: 'once', say: 'keepPlanning' },
  { kind: 'reject_once', name: /^no, start implementing now$/i, holds: 'once', say: 'skipPlan' },
  { kind: 'reject_always', name: /^always reject$/i, holds: 'project', say: 'rejectAlways' },
  { kind: 'allow_always', name: /^always allow$/i, holds: 'project', say: 'allowAlways' },
  { kind: 'allow_always', name: /^yes, and don't ask again for similar commands$/i, holds: 'project', say: 'alwaysSimilar' },
  { kind: 'allow_always', name: /^yes, and don't ask again for (?<what>.+) commands$/i, holds: 'project', say: 'alwaysCommands' },
  { kind: 'allow_always', name: /^(?:yes, and don't ask again for|always allow) (?<what>.+)$/i, holds: 'project', say: 'always' },
  { kind: 'allow_always', name: /^yes, allow reading from (?<what>.+) from this project$/i, holds: 'project', say: 'alwaysRead' },
  { kind: 'allow_always', name: /^yes, and always allow access to (?<what>.+) from this project$/i, holds: 'project', say: 'alwaysAccess' },
  // Claude Code writes the command into the project's file and keeps the folder in the session.
  { kind: 'allow_always', name: /^yes, and allow access to (?<where>.+?) and (?<what>.+) commands$/i, holds: 'project', say: 'commandsAndAccess' },
  { kind: 'allow_always', name: /^yes, and allow (?<where>.+?) access and (?<what>.+) commands$/i, holds: 'project', say: 'commandsAndAccess' },
  { kind: 'allow_always', name: /^yes, during this session$/i, holds: 'session', say: 'sessionReads' },
  { kind: 'allow_always', name: /^yes, allow all edits during this session$/i, holds: 'session', say: 'sessionEdits' },
  { kind: 'allow_always', name: /^yes, allow reading from (?<what>.+) during this session$/i, holds: 'session', say: 'sessionReadsIn' },
  { kind: 'allow_always', name: /^yes, allow all edits in (?<what>.+) during this session$/i, holds: 'session', say: 'sessionEditsIn' },
  { kind: 'allow_always', name: /^yes, and allow claude to edit its own settings for this session$/i, holds: 'session', say: 'sessionOwnSettings' },
  { kind: 'allow_always', name: /^yes, and use auto mode$/i, holds: 'mode', say: 'startAuto' },
  { kind: 'allow_always', name: /^yes, and bypass permissions$/i, holds: 'mode', say: 'startBypass' },
  { kind: 'allow_always', name: /^yes, auto-accept edits$/i, holds: 'mode', say: 'startEdits' },
  { kind: 'allow_always', name: /^yes, clear context(?: \(.*\))? and use auto mode$/i, holds: 'mode', say: 'freshAuto' },
  { kind: 'allow_always', name: /^yes, clear context(?: \(.*\))? and bypass permissions$/i, holds: 'mode', say: 'freshBypass' },
  { kind: 'allow_always', name: /^yes, clear context(?: \(.*\))? and auto-accept edits$/i, holds: 'mode', say: 'freshEdits' },
]

/** Why an agent asks, by the sentences its program is known to send. */
const REASONS: Record<string, Own> = { 'This command requires approval': 'reasonApproval' }

/** The page's words for a known reason; `null` for one that is the agent's own. */
export function useReasonWords(): (reason: string) => string | null {
  const t = useMessages(permissionMessages)
  return reason => {
    const known = reason.trim()
    return Object.hasOwn(REASONS, known) ? t(REASONS[known]!) : null
  }
}

/** Says a known option in the page's language; `null` for one that must stay as it came. `kind` is
 * left out for an answer the conversation keeps by its name alone. */
export function useOptionWords(): (name: string, kind?: string) => { text: string; holds: Holds } | null {
  const own = useMessages(permissionMessages)
  const t = useMessages(conversationMessages)
  return (name, kind) => {
    for (const known of KNOWN) {
      const found = kind === undefined || known.kind === kind ? known.name.exec(name.trim()) : null
      if (found === null) continue
      const { say, holds } = known
      if (say === 'allowOnce' || say === 'rejectOnce' || say === 'allowAlways' || say === 'rejectAlways') return { text: t(say), holds }
      // A command, a path or a host reads left to right inside either language.
      const named = Object.entries(found.groups ?? {}).map(([name, what]) => [name, `\u2066${what}\u2069`])
      return { text: own(say, Object.fromEntries(named)), holds }
    }
    return null
  }
}
