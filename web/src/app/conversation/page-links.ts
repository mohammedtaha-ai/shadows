// One job: telling a reply's links to the app's own pages from every other link.

interface HastNode {
  type: string
  tagName?: string
  properties?: Record<string, unknown>
  children?: HastNode[]
}

/** The tag a link to one of the app's pages is drawn by. */
export const PAGE_LINK = 'page-link'

/** A page a row stands on, and nothing that could name another host or an API route. */
const PAGE = /^\/(?:projects|aylul)\/[\w%./~-]+(?:#[\w%.~-]+)?$/

function mark(node: HastNode): void {
  const href = node.properties?.href
  if (node.tagName === 'a' && typeof href === 'string' && PAGE.test(href)) node.tagName = PAGE_LINK
  node.children?.forEach(mark)
}

/** A rehype plugin: runs after Streamdown's own, which draws every link that stays an `a`. */
export function rehypePageLinks() {
  return (tree: HastNode) => mark(tree)
}
