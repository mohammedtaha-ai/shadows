import { expect, it } from 'vitest'
import type { PageMark } from '@/desktop'
import { describePages } from './describe'
import { pagePictures, readMarked } from './read'

const mark: PageMark = {
  id: 3, kind: 'element', comment: 'make this bigger', selector: '#send', tag: 'button', role: 'button', name: 'Send · "now"',
  words: 'Send · money', found: true, seen: true, area: { x: 10, y: 20, width: 90, height: 30 },
  component: { names: ['SendButton', 'Card'], source: 'src/send.tsx', used: '' },
}
const pages = [
  { url: 'http://localhost:5173/', title: 'Bank · "home"', marks: [mark, { ...mark, id: 4, kind: 'pencil' as const, comment: '', area: null, component: null }] },
  { url: 'http://localhost:5173/login', title: '', marks: [{ ...mark, component: { ...mark.component!, used: 'src/routes/SignIn.tsx:23:5' }, id: 7, role: 'navigation', tag: 'div', name: '', words: '', seen: false }] },
]

it('reads back the words and the pages it was written from', () => {
  const read = readMarked(`Fix these\n\nplease\n\n${describePages(pages)}`)!
  expect(read.words).toBe('Fix these\n\nplease')
  expect(read.pages.map(({ url, title }) => [url, title])).toEqual([['http://localhost:5173/', "Bank · 'home'"], ['http://localhost:5173/login', '']])
  expect(read.pages[0]!.marks).toMatchObject([
    { id: 3, kind: 'element', comment: 'make this bigger', selector: '#send', role: '', name: "Send · 'now'", words: 'Send · money', component: 'SendButton in Card (src/send.tsx)' },
    { id: 4, kind: 'pencil', comment: '', component: '' },
  ])
  expect(read.pages[1]!.marks).toMatchObject([{ id: 7, role: 'navigation', name: '', words: '' }])
  expect(read.pages[1]!.marks[0]!.facts).toBe('`#send` · navigation · component SendButton in Card (src/send.tsx, used at src/routes/SignIn.tsx:23:5) · 90 × 30 px at 10, 20 · scrolled out of the picture')
})

it('reads marks alone, and nothing from any other message', () => {
  expect(readMarked(describePages(pages))!.words).toBe('')
  expect(readMarked(`${describePages(pages)}\nand one more thing`)).toBeNull()
  expect(readMarked('Make the button bigger')).toBeNull()
})

it('gives the pages their pictures only when every one is there', () => {
  const [photo, first, second] = [{ name: 'me.jpg' }, { name: 'page.png' }, { name: 'page.jpg' }]
  expect(pagePictures([photo, first, second], 2)).toEqual({ own: [photo], ofPages: [first, second] })
  expect(pagePictures([photo, second], 2)).toEqual({ own: [photo, second], ofPages: null })
})
