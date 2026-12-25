// One job: rendering the Planner's markdown in the reply voice, streamed or
// settled.

import { code } from '@streamdown/code'
import { Streamdown, defaultRehypePlugins, defaultRemarkPlugins } from 'streamdown'
import { rehypeDirAuto } from './bidi'
import { PAGE_LINK, rehypePageLinks } from './page-links'
import { ReplyCode } from './reply-code'
import { ReplyLink } from './reply-link'
import { remarkSoftBreaks } from './soft-breaks'

const plugins = { code }
const components = { inlineCode: ReplyCode, [PAGE_LINK]: ReplyLink }
// Streamdown's markdown (GFM, code meta), then a single newline kept as a break.
const remarkPlugins = [...Object.values(defaultRemarkPlugins), remarkSoftBreaks]
// Streamdown's own plugins first (raw HTML, sanitising, hardening), then the links
// to the app's pages and each block's direction on what they leave.
const rehypePlugins = [...Object.values(defaultRehypePlugins), rehypePageLinks, rehypeDirAuto]

/** While `live`, the text is still arriving: incomplete markdown is closed as
 * it streams and a purple cursor follows the last word. */
export function ReplyText({ text, live = false, compact = false }: { text: string; live?: boolean; compact?: boolean }) {
  return (
    <Streamdown
      plugins={plugins}
      components={components}
      remarkPlugins={remarkPlugins}
      rehypePlugins={rehypePlugins}
      isAnimating={live}
      caret={live ? 'block' : undefined}
      className={`reply-bidi ${compact ? 'text-sm leading-6' : 'font-serif text-[0.9375rem] leading-7'} text-foreground [&>*:last-child]:after:ms-0.5 [&>*:last-child]:after:text-accent-line [&>*:last-child]:after:motion-safe:animate-pulse`}
    >
      {text}
    </Streamdown>
  )
}
