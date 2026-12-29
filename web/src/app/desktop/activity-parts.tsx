// One job: the small pieces the Local activity page's two sections share.
import type { ComponentProps } from 'react'
import { Rich } from '@/i18n'

const code = <code dir="auto" className="font-mono text-xs break-all" />
const parts = { strong: <strong />, code, code2: code }

/** A sentence that names a tool, a command, a path or a session. */
export function Sentence(props: Omit<ComponentProps<typeof Rich>, 'parts'>) {
  return <Rich {...props} parts={parts} />
}

/** The lines a settings file would gain. */
export function PlanLines({ children }: { children: string }) {
  return <pre className="overflow-x-auto rounded-lg border border-border bg-input-background p-3 font-mono text-xs">{children}</pre>
}

/** What a section says when it holds nothing. */
export function Empty(props: ComponentProps<'p'>) {
  return <p className="rounded-xl border border-dashed border-border px-4 py-5 text-sm text-muted-foreground" {...props} />
}
