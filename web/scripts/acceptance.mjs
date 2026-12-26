// Called only by work_routes::browser_reviews_files_and_takes_them_back_out.
// No production account, existing project or mocked HTTP response participates.
import assert from 'node:assert/strict'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createRequire } from 'node:module'
import { chromium } from 'playwright'
import { build, preview } from 'vite'

const fixture = JSON.parse(process.env.SHADOWS_TEST_FIXTURE)
assert.match(fixture.origin, /^http:\/\/127\.0\.0\.1:\d+$/)
const { project, workflow, work, repo, folder } = fixture
const dist = await mkdtemp(join(tmpdir(), 'shadows-review-'))
const axePath = createRequire(import.meta.url).resolve('axe-core/axe.min.js')
const routes = [
  '/projects/' + repo + '/works/' + work,
  '/projects/' + project + '/workflows/' + workflow,
  '/projects/' + project + '/workflows/' + workflow + '/versions/1/tasks/1',
]
let browser
let server
try {
  const options = { logLevel: 'error', build: { outDir: dist } }
  await build({ ...options, define: { 'import.meta.env.VITE_SHADOWS_URL': JSON.stringify(fixture.origin) } })
  server = await preview({
    ...options,
    preview: {
      host: '127.0.0.1', port: fixture.port, strictPort: true,
    },
  })
  const baseURL = 'http://127.0.0.1:' + server.httpServer.address().port
  browser = await chromium.launch({ channel: process.env.ELON_BROWSER_CHANNEL || 'chrome' })
  for (const [language, theme, width] of [['ar','dark',375], ['en','dark',375], ['ar','light',1440], ['en','light',1440]]) {
    const response = await fetch(fixture.origin + '/api/me', {
      method: 'PATCH', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ command_id: crypto.randomUUID(), name: 'QA', language, theme }),
    })
    assert.equal(response.status, 200)
    const page = await browser.newPage({ baseURL, viewport: { width, height: 900 }, reducedMotion: 'reduce' })
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    page.on('response', r => { if (r.status() >= 400) errors.push([r.status(), new URL(r.url()).pathname]) })
    page.setDefaultTimeout(15000)
    for (const i of [1, 2, 0]) {
      await page.goto(routes[i])
      await page.getByText(['b.txt', 'Login', 'task 1'][i], {exact: true}).first().waitFor()
      await page.waitForFunction(lang => document.documentElement.lang === lang, language)
      assert.equal(await page.locator('html').getAttribute('dir'), language === 'ar' ? 'rtl' : 'ltr')
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false)
      await page.addScriptTag({path: axePath})
      const violations = await page.evaluate(async () => (await window.axe.run({
        runOnly: {type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']},
      })).violations.map(v => [v.id, v.nodes.map(n => n.target)]))
      assert.deepEqual(violations, [])
      if (process.env.ELON_REVIEW_DIR) {
        await page.screenshot({path: join(process.env.ELON_REVIEW_DIR, language + width + '-' + ['work', 'plan', 'task'][i] + '.png')})
      }
      console.log(language, width, routes[i], 'passed')
    }
    if (language === 'en' && width === 1440) {
      const file = join(folder, 'b.txt')
      const original = await readFile(join(folder, 'a.txt'))
      const accept = page.getByRole('button', {name: 'Accept', exact: true})
      await accept.focus()
      await page.keyboard.press('Enter')
      const dialog = page.locator('[role="dialog"],[role="alertdialog"]')
      await dialog.waitFor()
      await page.waitForFunction(() => document.activeElement?.closest('[role="dialog"],[role="alertdialog"]') != null)
      await page.keyboard.press('Escape')
      await dialog.waitFor({state: 'hidden'})
      await page.waitForFunction(button => document.activeElement === button, await accept.elementHandle(), {timeout: 3000})
      await assert.rejects(readFile(file), {code: 'ENOENT'})
      console.log('Keyboard cancellation verified on disk, focus returned')
      for (const name of ['Accept', 'Take it back out']) {
        await page.getByRole('button', {name, exact: true}).click()
        const confirm = page.locator('[role="dialog"],[role="alertdialog"]').getByRole('button', {name, exact: true})
        await confirm.waitFor()
        if (name === 'Accept') await assert.rejects(readFile(file), {code: 'ENOENT'})
        else assert.equal((await readFile(file, 'utf8')).trim(), 'written')
        await confirm.click()
        await confirm.waitFor({state: 'hidden'})
        if (name === 'Accept') {
          await page.getByRole('button', {name: 'Take it back out', exact: true}).waitFor()
        } else {
          const end = Date.now() + 15000
          while (Date.now() < end) {
            try { await readFile(file) } catch (error) {
              if (error.code === 'ENOENT') break
              throw error
            }
            await new Promise(resolve => setTimeout(resolve, 50))
          }
        }
        assert.deepEqual(await readFile(join(folder, 'a.txt')), original)
        if (name === 'Accept') assert.equal((await readFile(file, 'utf8')).trim(), 'written')
        else await assert.rejects(readFile(file), {code: 'ENOENT'})
        console.log(name, 'verified on disk')
      }
    }
    assert.deepEqual(errors, [])
    await page.close()
  }
} finally {
  await browser?.close()
  await server?.close()
  await rm(dist, {recursive: true, force: true})
}
