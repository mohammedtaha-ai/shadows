import { expect, it } from 'vitest'
import { plainWords } from './plain-words'

it.each([
  ['**Done.** The `openapi` file, *again*; see [the router](#router).', 'Done. The openapi file, again; see the router.'],
  ['## What changed\n\n\n\n- **`a.ts`** first\n- [x] second\n\n---\n> quoted', 'What changed\n\n• a.ts first\n• second\n\nquoted'],
  ['Run:\n```bash\n# all of **it**\nnpm test\n```\nthen stop', 'Run:\n# all of **it**\nnpm test\nthen stop'],
  ['| File | Lines |\n|---|---|\n| `a.ts` | 12 |', 'File   Lines\na.ts   12'],
  ['**تم الإصلاح** في `a.tsx`', 'تم الإصلاح في a.tsx'],
  // Marks that are not Markdown stay, in names, sums, paths and code.
  ['snake_case_name and __init__.py, 2 * 3 * 4, C:\\work\\_x, `**kept**`', 'snake_case_name and __init__.py, 2 * 3 * 4, C:\\work\\_x, **kept**'],
  // Cut by the sidecar in the middle of a mark.
  ['Look at **the long…', 'Look at the long…'],
  ['See [the docs](https://exa…', 'See the docs…'],
])('%j reads as clean text', (markdown, text) => expect(plainWords(markdown)).toBe(text))
