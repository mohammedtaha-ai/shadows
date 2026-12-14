// One job: turning a single newline in a reply's prose into a line break, as
// chat apps show it, where markdown would join the two lines into one.

interface MdastNode {
  type: string
  value?: string
  children?: MdastNode[]
}

// The line ending and the spaces around it; markdown keeps them in a text node.
const NEWLINE = /[\t ]*\r?\n[\t ]*/

/** Only `text` nodes are prose: code, inline code, raw HTML and math keep
 * their newlines, and block boundaries are not text, so lists, tables and
 * fenced blocks are left as markdown built them. */
function split(node: MdastNode): void {
  const children = node.children
  if (children === undefined) return
  node.children = children.flatMap(child => {
    if (child.type !== 'text' || child.value === undefined || !NEWLINE.test(child.value)) {
      split(child)
      return [child]
    }
    return child.value.split(NEWLINE).flatMap((line, i): MdastNode[] => {
      const text: MdastNode[] = line === '' ? [] : [{ type: 'text', value: line }]
      return i === 0 ? text : [{ type: 'break' }, ...text]
    })
  })
}

/** A remark plugin: runs after Streamdown's own, on the parsed markdown. */
export function remarkSoftBreaks() {
  return (tree: MdastNode) => split(tree)
}
