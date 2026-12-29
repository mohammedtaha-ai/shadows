// One job: a design as one document that asks for nothing. Some browsers (the browser pane of the
// Claude desktop app) drop every request a page without an origin makes to the daemon, and a
// design must stay without one. There, the app reads the page's files itself and puts them inside
// the page. Everywhere else the frame loads the page from the daemon, which is the truer picture:
// a file name a script puts together while it runs is found only there.
import { queryOptions } from '@tanstack/react-query'
import { mockupPageUrl, readMockupFile, type MockupRevision } from '@/api/mockups'

/** Whether this browser drops what a design's frame asks of the daemon. A frame of our own asks,
 * and only its answer counts: silence leaves the design where it always loaded from. */
export function framesDroppedQuery(projectId: string, revision: MockupRevision) {
  return queryOptions({
    queryKey: ['mockup-frames-dropped'],
    staleTime: Infinity,
    gcTime: Infinity,
    queryFn: async () => {
      const dropped = await askFromFrame(mockupPageUrl(projectId, revision, revision.entry_file))
      // A daemon that is away answers nobody: that says nothing about frames.
      if (dropped) await readMockupFile(projectId, revision, revision.entry_file)
      return dropped
    },
  })
}

function askFromFrame(url: string): Promise<boolean> {
  return new Promise(resolve => {
    const frame = document.createElement('iframe')
    let runs = false
    const end = (dropped: boolean) => {
      clearTimeout(timer)
      window.removeEventListener('message', hear)
      frame.remove()
      resolve(dropped)
    }
    const hear = (event: MessageEvent) => {
      if (event.source !== frame.contentWindow || !event.data?.shadowsProbe) return
      if (event.data.shadowsProbe === 'runs') runs = true
      else end(event.data.shadowsProbe === 'dropped')
    }
    const timer = setTimeout(() => end(runs), 3_000)
    window.addEventListener('message', hear)
    frame.hidden = true
    frame.setAttribute('sandbox', 'allow-scripts')
    frame.srcdoc = `<script>
      const tell = shadowsProbe => parent.postMessage({ shadowsProbe }, '*')
      tell('runs')
      fetch(${JSON.stringify(url).replaceAll('<', '\\u003c')}).then(() => tell('loads'), () => tell('dropped'))
    </script>`
    document.body.append(frame)
  })
}

export function inlinedPageQuery(projectId: string, revision: MockupRevision, page: string) {
  return queryOptions({
    queryKey: ['mockups', projectId, 'inlined', revision.mockup_id, revision.revision, page],
    // A saved revision never changes.
    staleTime: Infinity,
    queryFn: async () => {
      const wanted = revision.files.map(file => file.path)
        .filter(path => path === page || !(path.startsWith('source/') || isPage(path)))
      const files = new Map(await Promise.all(wanted.map(async path =>
        [path, await readMockupFile(projectId, revision, path)] as const)))
      const pages = revision.files.map(file => file.path).filter(isPage)
      return inlinePage(page, files, pages)
    },
  })
}

const isPage = (path: string) => /\.html?$/i.test(path)
const isScript = (path: string) => /\.m?js$/i.test(path)
const isStyle = (path: string) => /\.css$/i.test(path)

/** Names a file of the design from inside it. Not a scheme any browser loads. */
const HOME = 'mockup:/'
const address = (path: string) => HOME + path.split('/').map(encodeURIComponent).join('/')

/** The page with each file it names written in as a `data:` address. */
export async function inlinePage(page: string, files: ReadonlyMap<string, Blob>, pages: readonly string[]): Promise<string> {
  const texts = new Map<string, string>()
  const ready = new Map<string, string>()
  await Promise.all(Array.from(files, async ([path, blob]) => {
    if (isPage(path) || isScript(path) || isStyle(path)) texts.set(path, await blob.text())
    else ready.set(path, await dataUrl(blob))
  }))

  const inside = (from: string, reference: string) => {
    const value = reference.trim()
    if (!value || /^([a-z][a-z0-9+.-]*:|[/#?])/i.test(value)) return undefined
    try {
      const { pathname, hash } = new URL(value, address(from))
      return { path: decodeURIComponent(pathname.slice(1)), hash }
    } catch { return undefined }
  }
  /** A picture, font, stylesheet or data file. */
  const asset = (from: string, reference: string) => {
    const found = inside(from, reference)
    const data = found && ready.get(found.path)
    return data && data + found.hash
  }
  const css = (text: string, from: string) => text
    .replace(/url\(\s*(["']?)([^"')]+)\1\s*\)/gi, (all, _quote, reference: string) => {
      const data = asset(from, reference)
      return data ? `url("${data}")` : all
    })
    .replace(/(@import\s+)(["'])([^"'\n]+)\2/gi, (all, lead: string, _quote, reference: string) => {
      const data = asset(from, reference)
      return data ? `${lead}"${data}"` : all
    })
  // A stylesheet is ready once those it imports are.
  const opened = new Set<string>()
  const style = async (path: string) => {
    if (opened.has(path)) return
    opened.add(path)
    const text = texts.get(path)!
    for (const [, reference] of text.matchAll(/@import\s+(?:url\()?\s*["']?([^"')\s;]+)/gi)) {
      const next = inside(path, reference)?.path
      if (next && isStyle(next) && texts.has(next)) await style(next)
    }
    ready.set(path, await dataUrl(new Blob([css(text, path)], { type: 'text/css;charset=utf-8' })))
  }
  for (const path of texts.keys()) if (isStyle(path)) await style(path)

  // Modules that import each other cannot hold one another's data, so they import by name and
  // the page's import map says where each name is.
  const imported = new Set<string>()
  const js = (text: string, from: string) => text
    .replace(/(\bfrom\s*|\bimport\s*\(?\s*)(["'])(\.{1,2}\/[^"'\n]+)\2/g, (all, lead: string, quote: string, reference: string) => {
      const path = inside(from, reference)?.path
      if (!path || !isScript(path) || !texts.has(path)) return all
      imported.add(path)
      return lead + quote + address(path) + quote
    })
    .replace(/(new URL\(\s*)(["'`])([^"'`\n]+)\2\s*,\s*import\.meta\.url/g, (all, lead: string, _quote, reference: string) => {
      const data = asset(from, reference)
      return data ? `${lead}"${data}"` : all
    })
    .replace(/(?<![\w$.]|\b(?:const|let|var)\s+)(?:(?:window|document|self)\.)?location(?:(?:\.href)?\s*=\s*(["'])([^"'\n]+)\1|\.(?:assign|replace)\(\s*(["'])([^"'\n]+)\3\s*\))/g,
      (all, _set, set: string | undefined, _call, called: string | undefined) => {
        const path = inside(page, set ?? called ?? '')?.path
        return path && pages.includes(path) ? `${OPEN}('${address(path)}')` : all
      })
    // What a script puts in the page is named from the page.
    .replace(/(["'`])([^"'`()\s\\]{1,300}\.\w+)(?=\\?["'`])/g, (all, quote: string, reference: string) => {
      const data = asset(page, reference)
      return data ? quote + data : all
    })
  const scripts = new Map<string, string>()
  for (const [path, text] of texts) {
    if (isScript(path)) scripts.set(path, await dataUrl(new Blob([js(text, path)], { type: 'text/javascript;charset=utf-8' })))
  }
  const script = (reference: string) => scripts.get(inside(page, reference)?.path ?? '')

  const walk = (root: Document | DocumentFragment) => {
    for (const element of root.querySelectorAll('*')) {
      const tag = element.localName
      if (tag === 'template') walk((element as HTMLTemplateElement).content)
      else if (tag === 'style') element.textContent = css(element.textContent, page)
      else if (tag === 'script' && !element.hasAttribute('src')) {
        element.textContent = element.getAttribute('type') === 'importmap'
          ? element.textContent.replace(/(["'])(\.{1,2}\/[^"'\n]+)\1/g, (all, quote: string, reference: string) => {
              const data = script(reference)
              return data ? quote + data + quote : all
            })
          : js(element.textContent, page)
      }
      if (tag === 'link' && /preload|prefetch/i.test(element.getAttribute('rel') ?? '')) { element.remove(); continue }
      for (const { name, value } of [...element.attributes]) {
        if (name === 'style') element.setAttribute(name, css(value, page))
        else if (name.startsWith('on')) element.setAttribute(name, js(value, page))
        else if (name === 'srcset') {
          element.setAttribute(name, value.split(/,\s+/).map(choice => {
            const [reference, ...size] = choice.trim().split(/\s+/)
            return [asset(page, reference) ?? reference, ...size].join(' ')
          }).join(', '))
        } else if (['src', 'href', 'poster', 'xlink:href'].includes(name) && tag !== 'a') {
          const data = tag === 'script' ? script(value) : asset(page, value)
          if (!data) continue
          element.setAttribute(name, data)
          element.removeAttribute('integrity')
        }
      }
    }
  }
  const document = new DOMParser().parseFromString(texts.get(page) ?? '', 'text/html')
  walk(document)
  const add = (text: string, type?: string) => {
    const element = document.createElement('script')
    if (type) element.type = type
    element.textContent = text
    document.head.prepend(element)
  }
  add(`(${links})(${JSON.stringify(address(page)).replaceAll('<', '\\u003c')}, ${JSON.stringify(OPEN)})`)
  if (imported.size > 0) {
    add(JSON.stringify({ imports: Object.fromEntries(Array.from(imported, path => [address(path), scripts.get(path)])) }), 'importmap')
  }
  return `${document.doctype ? '<!doctype html>' : ''}${document.documentElement.outerHTML}`
}

const OPEN = '__openMockupPage'

// Runs in the design's page, which has no address of its own for a link to start from: a link to
// another page is told to the app, which shows it.
const links = `(page, name) => {
  const open = window[name] = address =>
    window.top.postMessage({ shadowsMockup: { open: decodeURIComponent(new URL(address, page).pathname.slice(1)) } }, '*')
  addEventListener('click', event => {
    const at = event.target instanceof Element ? event.target.closest('a[href], [data-screen]') : null
    if (!at || event.defaultPrevented || at.hasAttribute('data-screen')) return
    const href = at.getAttribute('href').trim()
    if (/^([a-z][a-z0-9+.-]*:|\\/)/i.test(href)) return
    event.preventDefault()
    if (href.startsWith('#')) location.hash = href
    else open(href)
  })
}`

function dataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(reader.result as string)
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(blob)
  })
}
