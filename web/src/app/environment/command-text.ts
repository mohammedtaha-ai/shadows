// One job: a command as the one line a person reads and types.
import type { CommandLine } from '@/api/environment'

const SHELL = /[|&;<>$`*?()~\n#]/u

export function commandText(run: CommandLine): string {
  if (run.type === 'shell') return run.line
  return [run.program, ...(run.args ?? [])].map(part => /^[^\s"']+$/u.test(part) ? part : `"${part}"`).join(' ')
}

/** A line that needs a shell goes to one whole; any other is a program and its arguments. */
export function readCommand(text: string): CommandLine {
  const line = text.trim()
  const parts = [...line.matchAll(/"([^"]*)"|'([^']*)'|(\S+)/gu)].map(match => match[1] ?? match[2] ?? match[3] ?? '')
  const mixed = parts.some(part => /["']/u.test(part))
  const assigns = /^\w+=/u.test(parts[0] ?? '')
  if (parts.length === 0 || mixed || assigns || SHELL.test(line)) return { type: 'shell', line }
  return { type: 'program', program: parts[0]!, args: parts.slice(1) }
}
