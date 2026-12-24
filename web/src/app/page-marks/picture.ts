// One job: a page's picture as a file Core takes.

/** What Core takes for one image, with room for the rest of the request. */
const MOST = 4.5 * 1024 * 1024

export function pictureBytes(png: string): Blob {
  return new Blob([Uint8Array.from(atob(png), letter => letter.charCodeAt(0))], { type: 'image/png' })
}

export async function pictureFile(png: string): Promise<File> {
  const taken = pictureBytes(png)
  if (taken.size <= MOST) return new File([taken], 'page.png', { type: 'image/png' })
  const bitmap = await createImageBitmap(taken)
  const canvas = Object.assign(document.createElement('canvas'), { width: bitmap.width, height: bitmap.height })
  canvas.getContext('2d')?.drawImage(bitmap, 0, 0)
  const smaller = await new Promise<Blob | null>(done => { canvas.toBlob(done, 'image/jpeg', 0.85) })
  return smaller === null ? new File([taken], 'page.png', { type: 'image/png' }) : new File([smaller], 'page.jpg', { type: 'image/jpeg' })
}
