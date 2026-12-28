// One job: marks as the words an agent reads beside the picture.
import { tr } from '@/i18n'
import type { PageMark } from '@/desktop'

export interface MarkedPage { readonly url: string; readonly title: string; readonly marks: readonly PageMark[] }

const DRAWN = { element: '', pencil: 'a pencil drawing over ', rectangle: 'a rectangle over ', text: 'words written on ' }
/** The page's words stay in quotes, on one line, so they read as what the page says. */
const quoted = (text: string) => `"${text.replace(/\s+/g, ' ').replaceAll('"', "'")}"`
const plain = (text: string) => text.replace(/\s+/g, ' ').replaceAll('`', "'")

/** What a chip calls the thing marked. */
export function markName(mark: PageMark): string {
  if (mark.kind !== 'element') return { pencil: tr('pageMarks.drawing'), rectangle: tr('pageMarks.rectangle'), text: tr('pageMarks.text') }[mark.kind]
  return mark.name || mark.words.slice(0, 60) || mark.component?.names[0] || mark.role || mark.tag
}

export function describePages(pages: readonly MarkedPage[]): string {
  return pages.map(({ url, title, marks }, index) => {
    const page = title === '' ? url : `${quoted(title)}, ${url}`
    const which = pages.length === 1 ? 'the picture' : `picture ${index + 1}`
    return [`I marked this page: ${page}. The numbers are the ones drawn in ${which}; quoted words are the page's own.`, ...marks.map(describe)].join('\n')
  }).join('\n\n')
}

function describe(mark: PageMark): string {
  const { area, component } = mark
  const what = `${DRAWN[mark.kind]}\`${plain(mark.selector)}\``
  const facts = [
    what,
    mark.role && mark.role !== mark.tag ? plain(mark.role) : '',
    mark.name && `named ${quoted(mark.name)}`,
    mark.words && mark.words !== mark.name && `reads ${quoted(mark.words)}`,
    component && `component ${plain(component.names.join(' in '))}${component.source ? ` (${plain(component.source)})` : ''}`,
    area === null ? 'no longer in the page' : `${mark.kind === 'text' ? '' : `${Math.round(area.width)} × ${Math.round(area.height)} px `}at ${Math.round(area.x)}, ${Math.round(area.y)}`,
    area !== null && !mark.seen && 'scrolled out of the picture',
  ]
  return `${mark.id}. ${mark.comment.replace(/\s*\n\s*/g, ' / ') || '(no comment)'}\n   ${facts.filter(Boolean).join(' · ')}`
}
