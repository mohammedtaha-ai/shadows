// Run against a local test project's /state screen. No model or real reviewer required.
// Only browser-local, synthetic verdicts are written inside a fresh, temporary context.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { chromium } from 'playwright'

const address = new URL(process.argv[2])
assert.equal(address.protocol, 'http:')
assert.equal(address.hostname, '127.0.0.1')
assert.match(address.pathname, /^\/projects\/[a-zA-Z0-9-]+\/state$/)
const ids = async path => {
  const csv = await readFile(new URL('../../docs/elon-ux/' + path, import.meta.url), 'utf8')
  return [...new Set([...csv.matchAll(/^([QDCVX]\d{3}),/gm)].map(m => m[1]))]
}
const catalog = await ids('hakim-review-2026-12-26.csv')
const focus = await ids('hakim-followup.csv')
assert.equal(catalog.length, 332)
assert.equal(focus.length, 115)
assert.ok(!catalog.includes('Q026'))
const browser = await chromium.launch({ channel: process.env.ELON_BROWSER_CHANNEL || 'msedge' })
try {
  const context = await browser.newContext({ reducedMotion: 'reduce', viewport: { width: 375, height: 900 } })
  const errors = []
  context.on('page', p => p.on('pageerror', e => errors.push(e.message)))
  await context.route('**/*', route => {
    const target = new URL(route.request().url())
    return target.hostname === '127.0.0.1' ? route.continue() : route.abort()
  })
  const page = await context.newPage()
  await page.goto(address.href)
  const toggle = page.getByRole('button', { name: /Hakim review|مراجعة حكيم/ })
  const panel = page.locator('section[aria-label]').filter({ has: page.locator('input[type=search]') }).last()
  const revision = panel.locator('input').first()
  const search = panel.getByRole('searchbox')
  const select = panel.getByRole('combobox')
  const save = panel.getByRole('button', { name: /^Save review$|^حفظ المراجعة$/ })
  const receipt = async () => JSON.parse(await panel.locator('textarea[readonly]').inputValue())
  const open = async () => {
    await toggle.click()
    await revision.fill('synthetic-check')
  }
  await open()
  for (const [i, id] of catalog.entries()) {
    assert.ok((await panel.locator('h3').innerText()).includes(id), id)
    if (i + 1 < catalog.length) await panel.getByRole('button', {name: /^Next$|^التالي$/}).click()
  }
  for (const [i, id] of focus.entries()) {
    await search.fill(id)
    assert.ok((await panel.locator('h3').innerText()).includes(id))
    await select.nth(2).selectOption(String(i % 5 + 1))
    await select.nth(3).selectOption(String(i % 4 + 1))
    await panel.locator('input').last().fill('SYNTHETIC-' + id)
    await save.click()
    assert.ok(await save.isDisabled())
  }
  await page.reload()
  await open()
  await panel.locator('summary').click()
  const current = await receipt()
  assert.equal(current.entries.length, focus.length)
  assert.equal(current.unchecked.length, catalog.length - focus.length)
  assert.equal(current.blockers.length, 23)
  for (const [i,id] of focus.entries()) {
    const row = current.entries.find(e => e.id === id)
    assert.equal(row.ref, 'SYNTHETIC-' + id)
    assert.equal(row.source, ['Implementer','Independent reviewer','Actual user','Automated check'][i % 4])
    assert.equal(row.state, ['Verified','Partial','Failed','Stale','Not applicable'][i % 5])
  }
  await revision.fill('unknown-revision')
  const fresh = await receipt()
  assert.equal(fresh.stale.length, focus.length)
  assert.deepEqual(fresh.entries, [])
  assert.ok(!JSON.stringify(fresh).includes('SYNTHETIC-'))
  assert.deepEqual(errors, [])
  console.log('Passed', await page.locator('html').getAttribute('lang'), catalog.length, focus.length)
} finally {
  await browser.close()
}
