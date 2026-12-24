// @vitest-environment happy-dom

import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import { planFixture, planListing } from '@/test/contract-fixtures'
import { answers } from '@/test/fake-daemon'
import { type TestApp, startApp, until } from '@/test/test-app'

const PAGE = '/projects/p1/workflows/w1'

let app: TestApp | null = null
afterEach(() => {
  app?.unmount()
  app = null
})

/** Unfolds the sidebar's Plan group. */
async function openPlans(app: TestApp) {
  await until(() => app.button('Plan') !== undefined)
  await act(async () => app.button('Plan')?.click())
}

describe('the Workflows section', () => {
  it('the sidebar lists the project’s plans, or invites asking for one', async () => {
    const a = (app = await startApp(PAGE, answers({ plans: [planListing(planFixture({ version: 2 }))] })))
    const sidebarLink = () =>
      [...document.querySelectorAll('nav[aria-label="Project"] a')].find((l) =>
        l.textContent?.includes('Login flow'),
      )
    await until(() => sidebarLink() !== undefined)
    const link = sidebarLink()
    expect(link?.textContent).toContain('Draft v2')
    expect(link?.getAttribute('href')).toBe(PAGE)
    a.unmount()

    const empty = (app = await startApp('/projects/p1', answers()))
    await openPlans(empty)
    await until(() => empty.text().includes('Ask the Planner for a plan'))
  })

  it('shows a sidebar error when plans cannot be listed', async () => {
    const routes = answers()
    routes['GET /api/projects/p1/workflows'] = () =>
      Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'database is locked' }, { status: 503 })
    const a = (app = await startApp('/projects/p1', routes))

    await until(() => a.text().includes('database is locked'))
    expect(a.container.querySelector('[role="alert"]')?.textContent).toContain('STORAGE_UNAVAILABLE')
  })

  it('lists active plans and folds the archived ones', async () => {
    const planA = planListing(
      planFixture({ id: 'w1', plan_id: 'planA', title: 'Active plan', plan_state: 'Active' }),
    )
    const planB = planListing(
      planFixture({ id: 'w2', plan_id: 'planB', title: 'Archived plan', plan_state: 'Archived' }),
    )

    const routes = answers()
    routes['GET /api/projects/p1/workflows'] = (request: Request) => {
      const url = new URL(request.url)
      if (url.searchParams.get('archived') === 'true') {
        return Response.json([planA, planB])
      }
      return Response.json([planA])
    }

    const a = (app = await startApp('/projects/p1', routes))
    await openPlans(a)
    await until(() => a.button('Archived plans1') !== undefined)
    const inSidebar = (title: string) => a.container.querySelector(`#app-sidebar a[title^="${title}"]`)
    expect(inSidebar('Active plan')).not.toBeNull()
    expect(inSidebar('Archived plan')).toBeNull()

    const button = a.button('Archived plans1')
    expect(button).toBeDefined()
    await act(async () => button?.click())

    await until(() => inSidebar('Archived plan') !== null)
  })
})
