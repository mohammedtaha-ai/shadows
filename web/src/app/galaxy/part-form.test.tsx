// @vitest-environment happy-dom
// The part form in the galaxy's drawer: what it sends and what it refuses to lose.
import { act } from 'react'
import { afterEach, expect, it } from 'vitest'
import { answers as baseAnswers } from '@/test/fake-daemon'
import type { DesignEdit, PartView } from '@/api/design'
import { designKeys } from '@/api/design'
import type { Galaxy } from '@/api/galaxy'
import { type TestApp, startApp, typeInto, until } from '@/test/test-app'

let app: TestApp | null = null

const node = (id: string): Galaxy['nodes'][number] =>
  ({ id: `part:${id}`, kind: 'part', parent: null, title: id, state: 'idea', progress: null, ref: { part_id: id } })
const galaxy = (...ids: string[]): Galaxy =>
  ({ project: { id: 'p1', name: 'Books' }, nodes: ids.map(node), links: [], truncated: false })
const answers = () => ({ ...baseAnswers(),
  'GET /api/projects/p1/galaxy': galaxy('n1', 'web', 'clients', 'parent'),
  'GET /api/projects/p1/design/parts':{revision:1,items:[],next:null},
  'GET /api/projects/p1/stage': {stage:'roadmap',missing:[],drift:[],map_revision:1} })
afterEach(() => { app?.unmount(); app = null })

/** The galaxy with one part selected and its form open. */
async function edit(part: string, fixture: Parameters<typeof startApp>[1]) {
  const a = app = await startApp(`/projects/p1/galaxy?view=list&node=part:${part}`, fixture)
  await until(() => a.button('Edit') !== undefined)
  act(() => a.button('Edit')!.click())
  // The drawer lives outside the app's own element.
  await until(() => document.querySelector('[aria-label="Part title"]') !== null)
  return a
}
const button = (name: string) => [...document.querySelectorAll('button')].find(b => b.textContent === name || b.getAttribute('aria-label') === name)
const text = () => document.body.textContent ?? ''
const part = (id: string, title = id, parent: string | null = null) => ({ id, parent, ordinal: 0, revision: 1,
  content: { title, responsibility: 'مسؤولية', design: 'تصميم', kind: null, folder: id, layers: [] } })
it('choosing_not_used_hides_the_place_and_asks_for_a_reason', async () => {
  const saved = {revision:1,part:{...part('n1'),content:{...part('n1').content,kind:'backend',
    layers:[{layer:'domain',place:'n1/domain',not_used:null}]}},ancestors:[],plans:[]}
  await edit('n1', {...answers(),
    'GET /api/projects/p1/design/parts/n1':saved,
    'GET /api/projects/p1/standards':{base:{version:2,parts:[{name:'backend',owns:'Logic',presence:'required',
      layers:[{id:'domain',role:'Business rules',required:true,elements:['entity'],may_use:[]}]}],rules:[]},additions:null},
  })
  await until(() => document.querySelector('[aria-label="domain usage"]') !== null)
  const usage = document.querySelector<HTMLSelectElement>('[aria-label="domain usage"]')!
  act(() => { usage.value='not-used'; usage.dispatchEvent(new Event('change',{bubbles:true})) })
  expect(document.querySelector('[aria-label="domain place"]')).toBeNull()
  expect(document.querySelector('[aria-label="domain reason"]')).not.toBeNull()
  act(() => { usage.value='used'; usage.dispatchEvent(new Event('change',{bubbles:true})) })
  expect(document.querySelector('[aria-label="domain reason"]')).toBeNull()
  expect(document.querySelector('[aria-label="domain place"]')).not.toBeNull()
})

it('an_optional_layer_has_no_row_until_added', async () => {
  const saved = {revision:1,part:{...part('web'),content:{...part('web').content,kind:'frontend'}},ancestors:[],plans:[]}
  await edit('web', {...answers(),
    'GET /api/projects/p1/design/parts/web':saved,
    'GET /api/projects/p1/standards':{base:{version:2,parts:[{name:'frontend',owns:'UI',presence:'waivable',
      layers:[{id:'design_system',role:'Shared components',required:false,elements:['component'],may_use:[]}]}],rules:[]},additions:null},
  })
  await until(() => button('Add design_system layer') !== undefined)
  expect(document.querySelector('[aria-label="design_system place"]')).toBeNull()
  act(() => button('Add design_system layer')!.click())
  expect(document.querySelector('[aria-label="design_system place"]')).not.toBeNull()
  expect(document.querySelector('[aria-label="design_system usage"]')).toBeNull()
  expect(document.querySelector('[aria-label="design_system reason"]')).toBeNull()
})

it('the_part_form_sends_one_folder_and_its_layers', async () => {
  const saved = {revision:1,part:{...part('n1'),content:{...part('n1').content,kind:'backend',
    layers:[{layer:'domain',place:'n1/domain',not_used:null}]}},ancestors:[],plans:[]}
  const a = await edit('n1', {...answers(),
    'GET /api/projects/p1/design/parts/n1':saved,
    'POST /api/projects/p1/design/edits':() => Response.json({code:'STAGE_BLOCKED',message:'Synthetic refusal'},{status:409}),
  })
  await until(() => document.querySelector('[aria-label="Part folder"]') !== null)
  typeInto(document.querySelector<HTMLInputElement>('[aria-label="Part folder"]')!, 'backend')
  act(() => button('Save part')?.click())
  await until(() => a.bodies.length > 0)
  expect(a.bodies.at(-1)).toMatchObject({ops:[{kind:'PartPut',content:{folder:'backend',layers:saved.part.content.layers}}]})
  expect(JSON.stringify(a.bodies.at(-1))).not.toContain('folders')
})

// The reason rule is Core's: the form sends the blank reason and shows Core's refusal.
it('a_not_used_layer_needs_a_reason_before_save', async () => {
  const saved = {revision:1,part:{...part('n1'),content:{...part('n1').content,kind:'backend',
    layers:[{layer:'domain',place:'n1/domain',not_used:null}]}},ancestors:[],plans:[]}
  const a = await edit('n1', {...answers(),
    'GET /api/projects/p1/design/parts/n1':saved,
    'POST /api/projects/p1/design/edits':async (r:Request) => {
      const body = await r.json() as DesignEdit
      const put = body.ops.find(op => op.kind === 'PartPut')
      return put?.kind === 'PartPut' && put.content.layers?.[0]?.not_used?.trim()
        ? Response.json({revision:2})
        : Response.json({code:'MAP_REFUSED',message:'layer domain of part n1 is not used and has no reason'},{status:409})
    },
  })
  await until(() => document.querySelector('[aria-label="domain usage"]') !== null)
  const usage = document.querySelector<HTMLSelectElement>('[aria-label="domain usage"]')!
  act(() => { usage.value='not-used'; usage.dispatchEvent(new Event('change',{bubbles:true})) })
  act(() => button('Save part')?.click())
  await until(() => text().includes('is not used and has no reason'))
  expect(a.bodies.at(-1)).toMatchObject({ops:[{kind:'PartPut',content:{layers:[{layer:'domain',place:'',not_used:''}]}}]})
  typeInto(document.querySelector<HTMLInputElement>('[aria-label="domain reason"]')!, 'No domain rules')
  act(() => button('Save part')?.click())
  await until(() => a.bodies.length === 2)
  expect(a.bodies.at(-1)).toMatchObject({ops:[{kind:'PartPut',content:{layers:[{layer:'domain',place:'',not_used:'No domain rules'}]}}]})
})

it('a_grouping_part_links_its_children_instead_of_layers', async () => {
  const parent = {...part('clients','Clients'),content:{...part('clients').content,kind:'frontend'}}
  const child = {...part('web','Web','clients'),content:{...part('web').content,kind:'frontend'}}
  await edit('clients', {...answers(),
    'GET /api/projects/p1/design/parts':(r:Request) => Response.json({revision:1,
      items:new URL(r.url).searchParams.get('parent') === 'clients' ? [child] : [parent],next:null}),
    'GET /api/projects/p1/design/parts/clients':{revision:1,part:parent,ancestors:[],plans:[]},
  })
  await until(() => text().includes('Groups: web'))
  expect(document.querySelector('[aria-label="Part layers"]')).toBeNull()
})

it('grouping_children_on_later_pages_are_reachable', async () => {
  const parent = {...part('clients'),content:{...part('clients').content,kind:'frontend'}}
  const child = {...part('web','Web','clients'),content:{...part('web').content,kind:'frontend'}}
  await edit('clients', {...answers(),
    'GET /api/projects/p1/design/parts':(r:Request) => {
      const query = new URL(r.url).searchParams
      return Response.json({revision:1,items:!query.has('parent') ? [parent]
        : query.has('after') ? [child] : [part('other','Other','clients')],
        next:query.has('parent') && !query.has('after') ? 'other' : null})
    },
    'GET /api/projects/p1/design/parts/clients':{revision:1,part:parent,ancestors:[],plans:[]},
  })
  await until(() => button('Load more child parts') !== undefined)
  act(() => button('Load more child parts')!.click())
  await until(() => text().includes('Groups:'))
  expect(document.querySelector('[aria-label="Part layers"]')).toBeNull()
})

it('a_failed_child_read_does_not_claim_the_part_has_no_group', async () => {
  const parent = {...part('clients'),content:{...part('clients').content,kind:'frontend'}}
  await edit('clients', {...answers(),
    'GET /api/projects/p1/design/parts':(r:Request) => new URL(r.url).searchParams.has('parent')
      ? Response.json({code:'STORAGE',message:'Children unavailable'},{status:503})
      : Response.json({revision:1,items:[parent],next:null}),
    'GET /api/projects/p1/design/parts/clients':{revision:1,part:parent,ancestors:[],plans:[]},
  })
  await until(() => text().includes('Children unavailable'))
  expect(document.querySelector('[aria-label="Part layers"]')).toBeNull()
})

it('an_untyped_parent_does_not_group_untyped_children', async () => {
  const parent = part('parent')
  const child = part('child','Child','parent')
  await edit('parent', {...answers(),
    'GET /api/projects/p1/design/parts':(r:Request) => Response.json({revision:1,
      items:new URL(r.url).searchParams.has('parent') ? [child] : [parent],next:null}),
    'GET /api/projects/p1/design/parts/parent':{revision:1,part:parent,ancestors:[],plans:[]},
  })
  await until(() => app!.calls.some(call => call.endsWith('/design/parts')))
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
  expect(text()).not.toContain('Groups:')
})

it('edits served goals and normalised folder input', async () => {
  const saved = {revision:1,part:{...part('n1'),content:{...part('n1').content,serves:['G1'],folder:'src',
    contract:{header:'Core contract',rules:['S1']}}},ancestors:[],plans:[]}
  const a = await edit('n1', {...answers(),
    'GET /api/projects/p1/design/parts/n1':saved,
    'GET /api/projects/p1/design/vision':{revision:1,content:{purpose:[],users:[],goals:[{id:'G1',text:'Read',revision:1,approved_from:null}],boundaries:[],technical_direction:[]}},
    'POST /api/projects/p1/design/edits':() => Response.json({code:'STAGE_BLOCKED',message:'missing part: backend'},{status:409}),
  })
  await until(() => document.querySelector('[aria-label="Part folder"]') !== null)
  typeInto(document.querySelector<HTMLTextAreaElement>('[aria-label="Part folder"]')!,'lib')
  act(() => button('Save part')?.click())
  await until(() => text().includes('missing part: backend'))
  const body = a.bodies.at(-1) as DesignEdit
  expect(body.ops[0]).toMatchObject({kind:'PartPut',content:{folder:'lib',serves:['G1']}})
})

it('part save replays the committed command after its follow-up read fails', async () => {
  let saved: PartView = { revision: 1, part: part('n1', 'قسم'), ancestors: [], plans: [] }
  let failReads = false
  let committed: DesignEdit | undefined
  const a = await edit('n1', {
    ...answers(),
    'GET /api/projects/p1/design/parts': { revision: 1, items: [saved.part], next: null },
    'GET /api/projects/p1/design/parts/n1': () => failReads
      ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'read unavailable' }, { status: 503 })
      : Response.json(saved),
    'POST /api/projects/p1/design/edits': async (request: Request) => {
      const body = await request.json() as DesignEdit
      if (committed) return JSON.stringify(body) === JSON.stringify(committed)
        ? Response.json({ revision: 2 })
        : Response.json({ code: 'REVISION_CONFLICT', message: 'already committed', current_revision: 2 }, { status: 409 })
      committed = body
      const put = body.ops.find(op => op.kind === 'PartPut')
      if (put?.kind !== 'PartPut') throw new Error('expected a part edit')
      saved = { ...saved, revision: 2, part: { ...saved.part, revision: 2, content: put.content } }
      failReads = true
      return Response.json({ revision: 2 })
    },
  })
  const title = () => document.querySelector<HTMLInputElement>('input[aria-label="Part title"]')
  await until(() => title()?.value === 'قسم')
  typeInto(title()!, 'تعديل محفوظ  ')
  act(() => button('Save part')?.click())
  await until(() => text().includes('read unavailable') && button('Save part')?.disabled === false)
  expect(title()?.value).toBe('تعديل محفوظ  ')
  failReads = false
  act(() => button('Save part')?.click())
  await until(() => a.bodies.length === 2)
  expect(a.bodies[1]).toEqual(a.bodies[0])
  await until(() => button('Save part')?.disabled === true && !text().includes('read unavailable'))
  expect(title()?.value).toBe('تعديل محفوظ  ')
  expect(text()).not.toContain('already committed')
})

// Dirty editors must not silently overwrite or erase work on invalidation.
it('a stale part form keeps what was typed until Reload', async () => {
  let saved = { revision: 1, part: part('child', 'ابن', 'old'), ancestors: [part('old', 'الأب')], plans: [] }
  await edit('child', {
    ...answers(), 'GET /api/projects/p1/galaxy': galaxy('child'),
    'GET /api/projects/p1/design/parts': (r: Request) => Response.json({ revision: 1, items: new URL(r.url).searchParams.get('parent') === 'child' ? [part('grandchild', 'حفيدة', 'child')] : [part('old', 'الأب')], next: null }),
    'GET /api/projects/p1/design/parts/child': () => Response.json(saved),
    'POST /api/projects/p1/design/edits': () => {
      saved = { revision: 2, part: { ...saved.part, content: { ...saved.part.content, title: 'جديد' }, parent: 'new' }, ancestors: [part('new', 'أب آخر')], plans: [] }
      return Response.json({ code: 'REVISION_CONFLICT', message: 'changed', current_revision: 2 }, { status: 409 })
    },
  })
  const title = () => document.querySelector<HTMLInputElement>('input[aria-label="Part title"]')
  await until(() => title()?.value === 'ابن')
  typeInto(title()!, 'نصي المحلي')
  act(() => button('Save part')?.click())
  await until(() => button('Reload') !== undefined)
  expect(title()?.value).toBe('نصي المحلي')
  act(() => button('Reload')?.click())
  await until(() => title()?.value === 'جديد')
})

it('a create retry keeps its command and revision after an unrelated refetch', async () => {
  let revision = 0
  let writes = 0
  const a = app = await startApp('/projects/p1/galaxy?view=list', {
    ...answers(),
    'GET /api/projects/p1/design/parts': () => Response.json({ revision, items: [], next: null }),
    'POST /api/projects/p1/design/edits': () => {
      writes++; revision = 1
      return writes === 1 ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'response lost' }, { status: 503 }) : Response.json({ revision: 1 })
    },
  })
  await until(() => button('Add part') !== undefined)
  act(() => button('Add part')!.click())
  await until(() => document.querySelector('input[aria-label="Part title"]') !== null)
  typeInto(document.querySelector<HTMLInputElement>('input[aria-label="Part title"]')!, 'قسم جديد')
  await until(() => (button('Create') as HTMLButtonElement | undefined)?.disabled === false)
  act(() => button('Create')!.click())
  await until(() => text().includes('response lost')).catch(e => { console.log('DBG', document.querySelector('[role=dialog]')?.textContent, app!.calls.join(' | ')); throw e })
  await act(async () => { await a.queryClient.invalidateQueries({ queryKey: designKeys.all('p1') }) })
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)) })
  act(() => button('Create')?.click())
  await until(() => writes === 2)
  const edits = a.bodies as { command_id: string; expected_revision: number; ops: unknown[] }[]
  expect(edits[0].expected_revision).toBe(0)
  expect(edits[1]).toEqual(edits[0])
})

it('before the first map there is no way to add a part, and the waiting proposal is named', async () => {
  const a = app = await startApp('/projects/p1/galaxy?view=list', {
    ...answers(), 'GET /api/projects/p1/stage': {stage:'map',missing:['database'],drift:['G4 is served by no part'],map_revision:0},
    'GET /api/projects/p1/map-proposals': [{id:'m1',thread_id:'t1',action:'first',status:'Pending',outdated:false}],
  })
  await until(() => a.text().includes('The first map comes from the Planner'))
  expect(button('Add part')).toBeUndefined()
  expect(a.text()).toContain('G4 is served by no part')
  expect(a.text()).toContain('1 map proposal awaits your approval')
  expect(a.container.querySelector('a[href="/projects/p1/threads/t1"]')).not.toBeNull()
})

it('the old Project map address opens the galaxy inside that part', async () => {
  const a = app = await startApp('/projects/p1/workspace?view=map&part=web', answers())
  await until(() => window.location.pathname === '/projects/p1/galaxy')
  const search = new URLSearchParams(window.location.search)
  expect([search.get('view'), search.get('in'), search.get('node')]).toEqual(['2d', 'part:web', 'part:web'])
  await until(() => a.container.querySelector('[aria-label="Selected item"]') !== null)
})
