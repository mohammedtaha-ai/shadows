// What of the person's selection can be quoted.

export interface Quotable {
  readonly range: Range
  readonly who: string
}

/** The selection, cut to the reply it begins in; `null` when it begins outside one. */
export function quotableSelection(area: HTMLElement): Quotable | null {
  const selection = window.getSelection()
  if (selection === null || selection.rangeCount === 0 || selection.isCollapsed) return null
  const range = selection.getRangeAt(0).cloneRange()
  const start = range.startContainer
  const host = (start instanceof Element ? start : start.parentElement)?.closest<HTMLElement>('[data-quote]')
  if (host == null || !area.contains(host)) return null
  if (!host.contains(range.endContainer)) range.setEnd(host, host.childNodes.length)
  return range.toString().trim() === '' ? null : { range, who: host.dataset.quote ?? '' }
}

/** The range's words as the browser would copy them: lines, table cells and code keep their breaks. */
export function textOf(range: Range): string {
  const selection = window.getSelection()
  if (selection === null) return range.toString().trim()
  selection.removeAllRanges()
  selection.addRange(range)
  const text = selection.toString()
  selection.removeAllRanges()
  // A code block's frame leaves runs of empty lines behind.
  return (text === '' ? range.toString() : text).replace(/\n{3,}/g, '\n\n').replace(/^\s*\n|\s+$/g, '')
}
