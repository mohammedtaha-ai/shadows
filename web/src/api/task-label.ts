// One job: a task's number as people read it.

const PARTS = 1_000_000
const SPAN = 1_000

/** The task this number is a part of and its place there, or null for a task of its own. Core numbers a part so, and
 * writes the same names in every message. */
export function partOf(number: number): { task: number; place: number } | null {
  if (number < PARTS) return null
  return { task: Math.floor((number - PARTS) / SPAN), place: (number - PARTS) % SPAN }
}

/** `T12`, or `T12.1` for the first part of a divided T12. */
export function taskLabel(number: number): string {
  const part = partOf(number)
  return part === null ? `T${number}` : `T${part.task}.${part.place}`
}
