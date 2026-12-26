// Run on a loopback test instance with a ready project containing eligible text files.
// Pass the full project state URL and, optionally, a substring of the expected lead.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const target = new URL(process.argv[2])
assert.equal(target.hostname, '127.0.0.1')
assert.equal(target.protocol, 'http:')
assert.match(target.pathname, /^\/projects\/[^/]+\/state$/)
const browser = await chromium.launch({ channel: process.env.ELON_BROWSER_CHANNEL || 'chrome' })
try {
  const page = await browser.newPage({ viewport: { width: 375, height: 900 } })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  await page.goto(target.href)
  await page.getByRole('button', { name: /Hakim review|مراجعة حكيم/ }).click()
  const start = page.getByRole('button', { name: /افحص الكود محليًا|Inspect code locally/ })
  await start.waitFor()
  const panel = start.locator('..')
  const read = /\/code\/file\?/
  const stale = /\/code\/files\?.*\blimit=1(?:&|$)/
  const failure = page.getByText(/تعذّر إكمال القراءة|Read incomplete/)
  const results = page.getByText(/ملفات المصدر المقروءة|Source files read/)
  page.on('request', request => {
    const url = new URL(request.url())
    if (url.hostname !== target.hostname || !['GET', 'OPTIONS'].includes(request.method())) {
      errors.push(request.method() + ' ' + url.pathname)
    }
  })

  let resume
  const pause = new Promise(resolve => { resume = resolve })
  await page.route(read, async route => {
    await pause
    await route.continue().catch(() => {})
  })
  const first = page.waitForRequest(read)
  await start.click()
  await first
  await page.getByRole('button', { name: /Stop inspection|إيقاف الفحص/ }).click()
  resume()
  await page.unroute(read)
  await start.waitFor()
  assert.equal(await results.count(), 0)
  assert.equal(await failure.count(), 0)

  await page.route(read, route => route.abort())
  await start.click()
  await failure.waitFor()
  await page.unroute(read)

  // Simulate a changed generation only at the final consistency check.
  let changed = false
  await page.route(stale, async route => {
    const response = await route.fetch()
    const json = await response.json()
    changed = true
    await route.fulfill({ response, json: { ...json, generation: json.generation + 1 } })
  })
  await start.click()
  await failure.waitFor()
  assert.ok(changed)
  assert.equal(await results.count(), 0)
  await page.unroute(stale)
  await start.click()
  await results.waitFor()
  assert.equal(await failure.count(), 0)
  if (process.argv[3]) assert.ok((await panel.innerText()).includes(process.argv[3]))
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), 0)
  assert.deepEqual(errors, [])
  console.log('PASS cancellation, failed read, stale generation, retry and narrow layout')
} finally {
  await browser.close()
}
