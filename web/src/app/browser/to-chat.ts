// One job: a page's picture, and the element chosen in it, put in the open message box.
import type { BrowserPicture } from '@/desktop'
import { offerToComposer } from '@/app/conversation'

/** What Core takes for one image, with room for the rest of the request. */
const MOST = 4.5 * 1024 * 1024

export async function sendToChat(picture: BrowserPicture): Promise<boolean> {
  return offerToComposer({ text: describe(picture), images: [await asFile(picture.png)] })
}

/** The page's own words stay inside quotes, so they read as what the page says. */
export function describe({ url, title, element }: Pick<BrowserPicture, 'url' | 'title' | 'element'>): string {
  const plain = (text: string) => text.replaceAll('`', "'")
  const page = title === '' ? url : `${plain(title)} (${url})`
  if (element === null) return `This page: ${page}\n`
  const name = element.label || (element.text.length > 80 ? `${element.text.slice(0, 80)}…` : element.text)
  return [
    `This element on ${page}, outlined in the picture:`,
    `\`${plain(element.selector)}\` (${plain(element.role || element.tag)}, ${element.width} × ${element.height})`,
    ...(name === '' ? [] : [`It says: "${plain(name)}"`]),
  ].join('\n') + '\n'
}

export function pictureBytes(png: string): Blob {
  return new Blob([Uint8Array.from(atob(png), letter => letter.charCodeAt(0))], { type: 'image/png' })
}

async function asFile(png: string): Promise<File> {
  const taken = pictureBytes(png)
  if (taken.size <= MOST) return new File([taken], 'page.png', { type: 'image/png' })
  const bitmap = await createImageBitmap(taken)
  const canvas = Object.assign(document.createElement('canvas'), { width: bitmap.width, height: bitmap.height })
  canvas.getContext('2d')?.drawImage(bitmap, 0, 0)
  const smaller = await new Promise<Blob | null>(done => { canvas.toBlob(done, 'image/jpeg', 0.85) })
  return smaller === null ? new File([taken], 'page.png', { type: 'image/png' }) : new File([smaller], 'page.jpg', { type: 'image/jpeg' })
}
