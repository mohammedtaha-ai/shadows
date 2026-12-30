// One job: marks as the words an agent reads beside the picture.
// `read.ts` reads them back from a sent message: the two change together.
import { tr } from '@/i18n'
import type { PageMark } from '@/desktop'

export interface MarkedPage { readonly url: string; readonly title: string; readonly marks: readonly PageMark[] }

const DRAWN = { element: '', pencil: 'a pencil drawing over ', rectangle: 'a rectangle over ', text: 'words written on ' }
/** The page's words stay in quotes, on one line, so they read as what the page says. */
const quoted = (text: string) => `"${text.replace(/\s+/g, ' ').replaceAll('"', "'")}"`
const plain = (text: string) => text.replace(/\s+/g, ' ').replaceAll('`', "'")

/** What a mark is called, live or sent. `component` is its first name; `last`, when nothing else names it. */
export function chosenName({ kind, name, words, component, role, last }: { kind: PageMark['kind']; name: string; words: string; component: string; role: string; last: string }): string {
  if (kind !== 'element') return { pencil: tr('pageMarks.drawing'), rectangle: tr('pageMarks.rectangle'), text: tr('pageMarks.text') }[kind]
  return name || words.slice(0, 60) || component || role || last
}

/** What a chip calls the thing marked. */
export function markName(mark: PageMark): string {
  return chosenName({ ...mark, component: mark.component?.names[0] ?? '', last: mark.tag })
}

export function describePages(pages: readonly MarkedPage[]): string {
  return pages.map(({ url, title, marks }, index) => {
    const page = title === '' ? url : `${quoted(title)}, ${url}`
    const which = pages.length === 1 ? 'the picture' : `picture ${index + 1}`
    return [`I marked this page: ${page}. The numbers are the ones drawn in ${which}; quoted words are the page's own.`, ...marks.map(describe)].join('\n')
  }).join('\n\n')
}

/** Where the element is written, and where its component is used. */
function places({ source, used }: NonNullable<PageMark['component']>): string {
  if (!source) return ''
  return ` (${plain(source)}${used ? `, used at ${plain(used)}` : ''})`
}

function describe(mark: PageMark): string {
  const { area, component } = mark
  const what = `${DRAWN[mark.kind]}\`${plain(mark.selector)}\``
  const facts = [
    what,
    mark.role && mark.role !== mark.tag ? plain(mark.role) : '',
    mark.name && `named ${quoted(mark.name)}`,
    mark.words && mark.words !== mark.name && `reads ${quoted(mark.words)}`,
    component && `component ${plain(component.names.join(' in '))}${places(component)}`,
    area === null ? 'no longer in the page' : `${mark.kind === 'text' ? '' : `${Math.round(area.width)} × ${Math.round(area.height)} px `}at ${Math.round(area.x)}, ${Math.round(area.y)}`,
    area !== null && !mark.seen && 'scrolled out of the picture',
  ]
  return `${mark.id}. ${mark.comment.replace(/\s*\n\s*/g, ' / ') || '(no comment)'}\n   ${facts.filter(Boolean).join(' · ')}`
}
