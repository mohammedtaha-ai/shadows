// Use a local test instance with an enabled add-on whose required secret is absent.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'
const base = new URL(process.argv[2])
assert.equal(base.hostname,'127.0.0.1')
const browser = await chromium.launch({channel:process.env.ELON_BROWSER_CHANNEL || 'chrome'})
try {
  const page = await browser.newPage({viewport:{width:1440,height:900}})
  await page.goto(new URL('/extensions/add-ons',base).href)
  const link = page.locator('p a[href*="environment"]').first()
  await link.waitFor({state:'visible', timeout:12000})
  const decoration = await link.evaluate(e => getComputedStyle(e).textDecorationLine)
  assert.ok(decoration.includes('underline'),'A text link must be distinguishable before hover')
  const target = new URL(await link.getAttribute('href'),base)
  assert.equal(target.origin,base.origin)
  await link.click()
  await page.waitForURL(target.href)
  assert.equal(new URL(page.url()).searchParams.get('section'),'environment')
  console.log('PASS environment link decoration and destination')
} finally { await browser.close() }
