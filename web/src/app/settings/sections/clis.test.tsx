// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest'
import type { SignIn } from '@/api/harnesses'
import { answers, codexConfigured } from '@/test/fake-daemon'
import { claudeHarness } from '@/test/contract-fixtures'
import { type Answer, startApp, type TestApp, until } from '@/test/test-app'

let app: TestApp | undefined
afterEach(() => { app?.unmount(); app = undefined; vi.restoreAllMocks() })

const held: SignIn = { state: 'unknown', stored: true, how: 'subscription', worked_at: null, refused_at: null }
const row = (name: string) => [...document.querySelectorAll('li')].find(item => item.querySelector('h3')?.textContent === name)?.textContent ?? ''

async function open(claude: Answer, codex: Answer) {
  app = await startApp('/?settings=clis', {
    ...answers({ harnesses: [claudeHarness, codexConfigured] }),
    'GET /api/harnesses/claude-code/account': claude, 'GET /api/harnesses/codex/account': codex,
  })
}

it('calls a sign-in working only when a turn worked on it', async () => {
  await open({ account: null, sign_in: held }, { account: null, sign_in: { ...held, state: 'signed_in', worked_at: '2026-12-01T10:00:00Z' } })
  await until(() => row('Codex').includes('Signed in with your subscription. A turn last worked on it'))
  expect(row('Claude Code')).toContain('no turn has shown yet that it works')
})

it('says a refused sign-in, and one that could not be asked about', async () => {
  await open({ account: null, sign_in: { ...held, refused_at: '2026-12-01T10:00:00Z' } }, () => new Response('no', { status: 500 }))
  await until(() => row('Claude Code').includes('was refused'))
  await until(() => document.querySelector('[role="dialog"] li [role="alert"]') !== null)
  expect(row('Codex')).not.toContain('Signed in')
})
