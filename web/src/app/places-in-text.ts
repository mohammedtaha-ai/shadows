// One job: finding the files a text names, with their lines, as tools and compilers write them.

// Folders, then a name with an extension, then its line as `:12:5` or `(12,5)`. Each part is bounded, so
// a long run of letters is never read again from each of its letters.
const PLACE = /((?:[A-Za-z]:[\\/]|\/)?(?:[\p{L}\p{N}_@.+~()[\]-]{1,80}[\\/]){0,24}[\p{L}\p{N}_@.+~()[\]-]{0,80}\.[A-Za-z][A-Za-z0-9]{0,9})(?::(\d{1,7})(?::\d{1,7})?|\((\d{1,7}),\d{1,7}\))?(?![\p{L}\p{N}_\\/])/gu
/** `example.com/page.html`: its first part is a machine's name, not a folder's. */
const HOST = /^[\w-]+(?:\.[\w-]+)+[\\/]/
const LONGEST = 200_000

export interface NamedPlace {
  readonly path: string
  readonly line?: number
  /** Where it stands in the text, and as what. */
  readonly at: number
  readonly text: string
}

/** Where a path begins after a bracket that opens before it and does not close in it. */
function afterOpenBracket(path: string): number {
  const open: number[] = []
  for (let at = 0; at < path.length; at += 1) {
    if (path[at] === '(' || path[at] === '[') open.push(at)
    else if (path[at] === ')' || path[at] === ']') open.pop()
  }
  return (open.at(-1) ?? -1) + 1
}

/** The places a text names. A name without a folder counts only with a line: `a.b` can be anything. */
export function placesIn(text: string): NamedPlace[] {
  if (text.length > LONGEST) return []
  return [...text.matchAll(PLACE)].flatMap(found => {
    const cut = afterOpenBracket(found[1]!)
    const path = found[1]!.slice(cut)
    const digits = found[2] ?? found[3]
    const line = digits === undefined ? undefined : Number(digits)
    const at = found.index + cut
    // Right after a slash or an `@` it is the rest of an address.
    if (HOST.test(path) || '/@'.includes(text[at - 1] ?? ' ') || (line === undefined && !/[\\/]/.test(path))) return []
    return [{ path, line, at, text: found[0].slice(cut) }]
  })
}
