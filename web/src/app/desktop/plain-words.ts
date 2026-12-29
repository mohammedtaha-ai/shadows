// One job: an agent's Markdown as plain text. The text is untrusted: it stays a string, so nothing in
// it is ever markup or a link, and a link's address is dropped with its brackets.

const FENCE = /^\s*(`{3,}|~{3,})/
const TABLE_ROW = /^\s*\|(.*)\|\s*$/
const RULE = /^\s*(?:([-*_])\s*(?:\1\s*){2,}|\|?[\s:|-]*--[\s:|-]*\|[\s:|-]*)$/

export function plainWords(markdown: string): string {
  let fence = ''
  const lines: string[] = []
  for (const line of markdown.split(/\r?\n/)) {
    const mark = FENCE.exec(line)?.[1]
    if (fence === '' && mark) fence = mark
    else if (fence !== '' && mark?.startsWith(fence) && line.trim() === mark) fence = ''
    else if (fence !== '') lines.push(line)
    else if (!RULE.test(line)) lines.push(plainLine(line))
  }
  return lines.join('\n').replace(/\n(?:[^\S\n]*\n){2,}/g, '\n\n').trim()
}

function plainLine(line: string): string {
  const cells = TABLE_ROW.exec(line)?.[1]
  return plainInline(cells === undefined
    ? line.replace(/^(?:\s*>)+\s?/, '').replace(/^\s*#{1,6}\s+/, '').replace(/^(\s*)[-*+]\s+(?:\[[ xX]\]\s+)?/, '$1• ')
    : cells.split('|').map(cell => cell.trim()).join('   '))
}

function plainInline(line: string): string {
  // Code and escaped marks are the author's own characters: set aside while the marks around them go.
  const kept: string[] = []
  const keep = (text: string) => `\uE000${kept.push(text) - 1}\uE001`
  return line
    .replace(/(`+)(.+?)\1(?!`)/g, (_, _ticks, code: string) => keep(code))
    .replace(/\\([\\`*_{}[\]()#+.!|~>-])(?=[^\w]|$)/g, (_, mark: string) => keep(mark))
    // Shadows' sidecar cuts a long message with "…", which can leave a mark open.
    .replace(/\[([^\]]+)\]\([^)]*…$/, '$1…')
    .replace(/!?\[([^\]]*)\]\((?:[^()]|\([^()]*\))*\)/g, '$1')
    .replace(/\*\*(?=\S)(.+?)(?<=\S)\*\*/g, '$1')
    .replace(/(?<!\w)__(?=\S)(.+?)(?<=\S)__(?!\.?\w)/g, '$1')
    .replace(/~~(?=\S)(.+?)(?<=\S)~~/g, '$1')
    .replace(/(?<![\w*])\*(?=[^\s*])([^*]+?)(?<=\S)\*(?![\w*])/g, '$1')
    .replace(/(?<!\w)_(?=[^\s_])([^_]+?)(?<=\S)_(?!\w)/g, '$1')
    .replace(/(?:\*\*|`)(?=[^*`]*…$)/, '')
    .replace(/\uE000(\d+)\uE001/g, (whole, at: string) => kept[Number(at)] ?? whole)
}
