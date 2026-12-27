// One job: rendering the Planner's markdown in the reply voice, streamed or
// settled.

import { directionOf } from '@/app/text-direction'
import { Streamdown, defaultRehypePlugins, defaultRemarkPlugins } from 'streamdown'
import { rehypeDirAuto } from './bidi'
import { codeHighlighter } from './highlight'
import { remarkSoftBreaks } from './soft-breaks'

const plugins = { code: codeHighlighter }
// Streamdown's markdown (GFM, code meta), then a single newline kept as a break.
const remarkPlugins = [...Object.values(defaultRemarkPlugins), remarkSoftBreaks]
// Streamdown's own plugins first (raw HTML, sanitising, hardening), then each
// block's direction on what they leave.
const rehypePlugins = [...Object.values(defaultRehypePlugins), rehypeDirAuto]

/** While `live`, the text is still arriving: incomplete markdown is closed as
 * it streams and a purple cursor follows the last word. */
export function ReplyText({ text, live = false, compact = false }: { text: string; live?: boolean; compact?: boolean }) {
  return (
    // Lists and tables take the text's own direction, not the page's.
    <div dir={directionOf(text)} className="contents">
      <Streamdown
        plugins={plugins}
        remarkPlugins={remarkPlugins}
        rehypePlugins={rehypePlugins}
        isAnimating={live}
        caret={live ? 'block' : undefined}
        className={`reply-bidi ${compact ? 'text-sm leading-6' : 'font-serif text-[15px] leading-7'} text-foreground [&>*:last-child]:after:ms-0.5 [&>*:last-child]:after:text-accent-line [&>*:last-child]:after:motion-safe:animate-pulse`}
      >
        {text}
      </Streamdown>
    </div>
  )
}
