// The request each design call sends, read off a stubbed `fetch`: the route,
// and the fact that it went through client.ts's one client.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { acceptDecision, getOutcome, getPart, getVision } from './design'
import { declineDecision, declineMapProposal, declineRoadmapProposal, declineVisionProposal, designKeys, waitingQuery } from './design'

afterEach(() => vi.unstubAllGlobals())

/** Stubs `fetch` to answer `answer`, recording each request's full URL. */
function record(answer: () => Response) {
  const calls: string[] = []
  vi.stubGlobal('fetch', async (r: Request) => {
    calls.push(r.url)
    return answer()
  })
  return { calls }
}

describe('design', () => {
  it('reads each route through the shared client', async () => {
    const { calls } = record(() =>
      Response.json({
        revision: 0,
        content: {},
        id: 'x',
        parent: null,
        ordinal: 0,
        ancestors: [],
        plans: [],
        parts: [],
      }),
    )
    await getVision('p1')
    await getPart('p1', 'part-1')
    await getOutcome('p1', 'out-1')
    expect(calls).toEqual([
      'http://127.0.0.1:4318/api/projects/p1/design/vision',
      'http://127.0.0.1:4318/api/projects/p1/design/parts/part-1',
      'http://127.0.0.1:4318/api/projects/p1/design/outcomes/out-1',
    ])
  })

  it('accept_sends_the_version_and_command_id', async () => {
    const calls: { url: string; method: string; body: unknown }[] = []
    vi.stubGlobal('fetch', async (r: Request) => {
      calls.push({ url: r.url, method: r.method, body: await r.json() })
      return Response.json({ id: 'D1', version: 2, state: 'accepted' })
    })
    await acceptDecision('p1', 'D1', 2, 'cmd-1')
    expect(calls).toEqual([{
      url: 'http://127.0.0.1:4318/api/projects/p1/decisions/D1/accept', method: 'POST',
      body: { command_id: 'cmd-1', version: 2 },
    }])
  })
})

it('reads the project queue and sends all decline commands through the design API', async () => {
  const calls: Request[] = []
  vi.stubGlobal('fetch', async (request: Request) => {
    calls.push(request)
    return Response.json(request.method === 'GET' ? { items: [], answered: [] } : {})
  })
  expect(waitingQuery('p1').queryKey.slice(0, -1)).toEqual(designKeys.all('p1'))
  await expect(waitingQuery('p1').queryFn!({} as never)).resolves.toEqual({ items: [], answered: [] })
  await declineVisionProposal('p1', 'v1', 'cv')
  await declineMapProposal('p1', 'm1', 'cm')
  await declineRoadmapProposal('p1', 'r1', 'cr')
  await declineDecision('p1', 'D1', 2, 'cd')
  expect(calls.map(call => `${call.method} ${new URL(call.url).pathname}`)).toEqual([
    'GET /api/projects/p1/waiting',
    'POST /api/projects/p1/vision-proposals/v1/decline',
    'POST /api/projects/p1/map-proposals/m1/decline',
    'POST /api/projects/p1/roadmap-proposals/r1/decline',
    'POST /api/projects/p1/decisions/D1/decline',
  ])
  expect(await Promise.all(calls.slice(1).map(call => call.json()))).toEqual([
    { command_id: 'cv' }, { command_id: 'cm' }, { command_id: 'cr' }, { command_id: 'cd', version: 2 },
  ])
})
