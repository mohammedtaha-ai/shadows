// One job: colouring a reply's code blocks, as Streamdown's code highlighter. A block is known by
// its whole text, and one that is still streaming is tokenised only from its last finished line.

import type { HighlighterCore, LanguageInput, ThemedToken, TokensResult } from 'shiki/core'
import type { CodeHighlighterPlugin } from 'streamdown'

const THEMES: [string, string] = ['github-light', 'github-dark']

const LANGUAGES: Record<string, () => Promise<{ default: unknown }>> = {
  bash: () => import('shiki/langs/shellscript.mjs'),
  c: () => import('shiki/langs/c.mjs'),
  cpp: () => import('shiki/langs/cpp.mjs'),
  csharp: () => import('shiki/langs/csharp.mjs'),
  css: () => import('shiki/langs/css.mjs'),
  dart: () => import('shiki/langs/dart.mjs'),
  diff: () => import('shiki/langs/diff.mjs'),
  dockerfile: () => import('shiki/langs/dockerfile.mjs'),
  go: () => import('shiki/langs/go.mjs'),
  graphql: () => import('shiki/langs/graphql.mjs'),
  html: () => import('shiki/langs/html.mjs'),
  ini: () => import('shiki/langs/ini.mjs'),
  java: () => import('shiki/langs/java.mjs'),
  javascript: () => import('shiki/langs/javascript.mjs'),
  json: () => import('shiki/langs/json.mjs'),
  jsonc: () => import('shiki/langs/jsonc.mjs'),
  jsx: () => import('shiki/langs/jsx.mjs'),
  kotlin: () => import('shiki/langs/kotlin.mjs'),
  lua: () => import('shiki/langs/lua.mjs'),
  make: () => import('shiki/langs/make.mjs'),
  markdown: () => import('shiki/langs/markdown.mjs'),
  php: () => import('shiki/langs/php.mjs'),
  powershell: () => import('shiki/langs/powershell.mjs'),
  python: () => import('shiki/langs/python.mjs'),
  ruby: () => import('shiki/langs/ruby.mjs'),
  rust: () => import('shiki/langs/rust.mjs'),
  scss: () => import('shiki/langs/scss.mjs'),
  sql: () => import('shiki/langs/sql.mjs'),
  svelte: () => import('shiki/langs/svelte.mjs'),
  swift: () => import('shiki/langs/swift.mjs'),
  toml: () => import('shiki/langs/toml.mjs'),
  tsx: () => import('shiki/langs/tsx.mjs'),
  typescript: () => import('shiki/langs/typescript.mjs'),
  vue: () => import('shiki/langs/vue.mjs'),
  xml: () => import('shiki/langs/xml.mjs'),
  yaml: () => import('shiki/langs/yaml.mjs'),
}

const ALIASES: Record<string, string> = {
  'c#': 'csharp', 'c++': 'cpp', cs: 'csharp', docker: 'dockerfile', js: 'javascript', kt: 'kotlin',
  makefile: 'make', md: 'markdown', mjs: 'javascript', cjs: 'javascript', mts: 'typescript', cts: 'typescript',
  ps1: 'powershell', py: 'python', rb: 'ruby', rs: 'rust', sh: 'bash', shell: 'bash', shellscript: 'bash',
  ts: 'typescript', yml: 'yaml', zsh: 'bash',
}

const KEPT = 40
/** A block's colours, and where its finished lines end so a longer block can go on from there. */
interface Held {
  result: TokensResult
  lang: string
  code: string
  /** Characters up to and including the last newline, the tokens of those lines and the grammar after them. */
  done: number
  lines: ThemedToken[][]
  state: TokensResult['grammarState']
}
const cache = new Map<string, Held>()

let core: Promise<HighlighterCore> | undefined
let highlighter: HighlighterCore | undefined
const loading = new Map<string, Promise<void>>()

function load(lang: string): Promise<void> {
  let pending = loading.get(lang)
  if (!pending) {
    core ??= Promise.all([
      import('shiki/core'), import('shiki/engine/javascript'),
      import('shiki/themes/github-light.mjs'), import('shiki/themes/github-dark.mjs'),
    ]).then(async ([{ createHighlighterCore }, { createJavaScriptRegexEngine }, light, dark]) =>
      createHighlighterCore({
        themes: [light.default, dark.default], langs: [],
        engine: createJavaScriptRegexEngine({ forgiving: true }),
      }))
    pending = core.then(async made => {
      const grammar = LANGUAGES[lang]
      if (grammar) await made.loadLanguage((await grammar()).default as LanguageInput)
      highlighter = made
    })
    loading.set(lang, pending)
    // A chunk that did not arrive is asked for again by the next block.
    pending.catch(() => { loading.delete(lang); if (highlighter === undefined) core = undefined })
  }
  return pending
}

const loaded = new Set<string>()

function tokenise(lang: string, code: string): TokensResult {
  const key = `${lang}\n${code}`
  const held = cache.get(key)
  if (held) {
    cache.delete(key)
    cache.set(key, held)
    return held.result
  }
  let before: Held | undefined
  for (const entry of cache.values()) {
    if (entry.lang === lang && entry.done > (before?.done ?? 0) && code.startsWith(entry.code.slice(0, entry.done))) before = entry
  }
  const themes = { light: THEMES[0], dark: THEMES[1] }
  const run = (text: string, grammarState: Held['state']) =>
    highlighter!.codeToTokens(text, { lang, themes, grammarState })
  const done = code.lastIndexOf('\n') + 1
  let lines = before?.lines ?? []
  let state = before?.state
  if (done > (before?.done ?? 0)) {
    const finished = run(code.slice(before?.done ?? 0, done - 1), state)
    lines = [...lines, ...finished.tokens]
    state = finished.grammarState
  }
  const tail = run(code.slice(done), state)
  const result = { ...tail, tokens: [...lines, ...tail.tokens] }
  // A block that grew replaces its shorter self.
  if (before && code.startsWith(before.code)) cache.delete(`${before.lang}\n${before.code}`)
  cache.set(key, { result, lang, code, done, lines, state })
  if (cache.size > KEPT) cache.delete(cache.keys().next().value!)
  return result
}

function languageOf(name: string): string {
  const id = name.trim().toLowerCase()
  const known = ALIASES[id] ?? id
  return known in LANGUAGES ? known : 'text'
}

export const codeHighlighter: CodeHighlighterPlugin = {
  name: 'shiki',
  type: 'code-highlighter',
  getSupportedLanguages: () => Object.keys(LANGUAGES),
  supportsLanguage: language => languageOf(language) !== 'text',
  getThemes: () => THEMES,
  highlight({ code, language }, callback) {
    const lang = languageOf(language)
    if (loaded.has(lang)) return tokenise(lang, code)
    load(lang).then(() => {
      loaded.add(lang)
      callback?.(tokenise(lang, code))
    }).catch(error => console.error('Code could not be coloured:', error))
    return null
  },
}
