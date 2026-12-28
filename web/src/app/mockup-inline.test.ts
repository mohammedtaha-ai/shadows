// @vitest-environment happy-dom
import { expect, it } from 'vitest'
import { inlinePage } from './mockup-inline'

const typeOf = (path: string) => ({ html: 'text/html', css: 'text/css', js: 'text/javascript', json: 'application/json' })[path.split('.').pop()!] ?? 'image/png'
const written = async (page: string, files: Record<string, string>) => {
  const html = await inlinePage(page, new Map(Object.entries(files).map(([path, text]) => [path, new Blob([text], { type: typeOf(path) })])),
    Object.keys(files).filter(path => path.endsWith('.html')).concat('about.html'))
  return new DOMParser().parseFromString(html, 'text/html')
}
const opened = (url: string | null | undefined) => {
  expect(url).toMatch(/^data:[^,]+;base64,/)
  return atob(url!.split(',')[1])
}

it('a written page holds its styles, pictures and what its stylesheets import', async () => {
  const page = await written('app/index.html', {
    'app/index.html': '<!doctype html><link rel="stylesheet" href="../css/main.css"><body><img src="a%20b.png"><a href="../about.html">About</a>',
    'app/a b.png': 'picture', 'css/main.css': '@import "more.css"; b{background:url(../font.png)}',
    'css/more.css': '@import "main.css"; i{color:red}', 'font.png': 'font',
  })
  expect(page.doctype).not.toBeNull()
  expect(opened(page.querySelector('img')!.getAttribute('src'))).toBe('picture')
  const css = opened(page.querySelector('link')!.getAttribute('href'))
  expect(opened(/url\("([^"]+)"\)/.exec(css)![1])).toBe('font')
  expect(opened(/@import "([^"]+)"/.exec(css)![1])).toContain('i{color:red}')
  // A link stays a link: the page asks the app for it.
  expect(page.querySelector('a')!.getAttribute('href')).toBe('../about.html')
})

it('modules that import each other find one another by name', async () => {
  const page = await written('index.html', {
    'index.html': '<!doctype html><script type="module" src="./js/a.js"></script>',
    'js/a.js': 'import{b}from"./b.js";import("./b.js");x(new URL("../p.png",import.meta.url))', 'js/b.js': "import {a} from './a.js'", 'p.png': 'picture',
  })
  const { imports } = JSON.parse(page.querySelector('script[type=importmap]')!.textContent)
  expect(Object.keys(imports).sort()).toEqual(['mockup:/js/a.js', 'mockup:/js/b.js'])
  // The page's own script and the one others import are one module, not two.
  expect(page.querySelector('script[src]')!.getAttribute('src')).toBe(imports['mockup:/js/a.js'])
  const a = opened(imports['mockup:/js/a.js'])
  expect(a).toContain('from"mockup:/js/b.js"')
  expect(a).toContain('import("mockup:/js/b.js")')
  expect(a).toMatch(/new URL\("data:/)
})

it('a script finds the pictures it names, and a page it goes to is asked of the app', async () => {
  const page = await written('index.html', {
    'index.html': `<!doctype html><button onclick="location.href='about.html'">Go</button><script>const to = 'index'; box.innerHTML = '<img src="p.png">'; if (go) (location.assign("about.html")); location.href = 'https://example.com/'</script>`,
    'p.png': 'picture',
  })
  expect(page.querySelector('button')!.getAttribute('onclick')).toBe("__openMockupPage('mockup:/about.html')")
  const script = [...page.querySelectorAll('script')].at(-1)!.textContent
  expect(script).toContain('<img src="data:')
  expect(script).toContain("(__openMockupPage('mockup:/about.html'));")
  expect(script).toContain("location.href = 'https://example.com/'")
})
