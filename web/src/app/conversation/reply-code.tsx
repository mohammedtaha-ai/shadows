// One job: a word of code inside a reply. One that names a file of the project opens it.

import type { ComponentProps } from 'react'
import { FilePath } from '../file-path'
import { placesIn } from '../places-in-text'

/** No path is longer, and a reply is drawn again with every word that arrives. */
const LONGEST = 400

export function ReplyCode({ children, dir }: ComponentProps<'code'>) {
  const text = typeof children === 'string' ? children : ''
  const place = text.length > LONGEST ? undefined : placesIn(text)[0]
  return (
    // The attribute and the look are Streamdown's own, and `index.css` finds the word by the attribute.
    <code dir={dir} data-streamdown="inline-code" className="rounded bg-muted px-1.5 py-0.5 font-mono text-sm">
      {place?.text === text ? <FilePath path={place.path} line={place.line}>{text}</FilePath> : children}
    </code>
  )
}
