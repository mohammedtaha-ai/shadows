// One job: a sentence that holds names from the machine, such as a branch or a size.
import { Ltr } from '@/i18n'

/** `text` is a message with its `{name}` places still in it. Each value reads left to right by itself, so
 * `origin/main` or `1.2 MB` stays whole inside Arabic words. */
export function Sentence({ text, values }: { text: string; values: Readonly<Record<string, string | number>> }) {
  return <>{text.split(/(\{\w+\})/).map((part, index) => {
    const value = part.startsWith('{') ? values[part.slice(1, -1)] : undefined
    return value === undefined ? part : <Ltr key={index}>{value}</Ltr>
  })}</>
}
