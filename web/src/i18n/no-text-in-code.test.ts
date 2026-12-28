import { globSync, readFileSync } from 'node:fs'
import ts from 'typescript'
import { expect, it } from 'vitest'

const READ = new Set(['aria-label', 'aria-description', 'title', 'placeholder', 'label', 'alt'])
/** Names, codes and examples that are the same in every language. */
const SAME = /^(Shadows|AYLUL|Claude Code|Codex|MiniMax|CLI|URL|Design|HEAD:|NAME|العربية|[A-Z_]+_KEY|https:.*|\.ts, \.tsx)$/

// The identity board's words are a sample of the fonts, Arabic on purpose.
it('a text a person reads is in src/locales, not in the code', () => {
  const found: string[] = []
  for (const file of globSync('src/**/*.tsx').filter(name => !name.includes('.test.') && !name.endsWith('identity-board.tsx') && !name.replaceAll('\\', '/').includes('/test/'))) {
    const source = ts.createSourceFile(file, readFileSync(file, 'utf8'), ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX)
    const see = (node: ts.Node, text: string) => {
      const words = text.trim()
      if (/\p{L}{2}/u.test(words) && !SAME.test(words)) found.push(`${file}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1} ${words}`)
    }
    const visit = (node: ts.Node) => {
      if (ts.isJsxText(node)) see(node, node.text)
      if (ts.isJsxAttribute(node) && READ.has(node.name.getText()) && node.initializer && ts.isStringLiteral(node.initializer)) see(node, node.initializer.text)
      ts.forEachChild(node, visit)
    }
    visit(source)
  }
  expect(found.join("\n")).toBe("")
})
