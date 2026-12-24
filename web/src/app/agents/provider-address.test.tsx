// @vitest-environment happy-dom
// A key goes only to the address it was saved or tested for.
import { act } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import type { Person } from '@/api/person'
import { answers } from '@/test/fake-daemon'
import { startApp, typeInto, until, type Answer, type TestApp } from '@/test/test-app'
import { agentsMessages } from './messages'

let app: TestApp | null = null
afterEach(() => { app?.unmount(); app = null; window.localStorage.clear() })

type Body = { command_id?: string; preset?: string | null; base_url?: string; api_key?: string; label?: string | null }
const ONE = 'https://one.example/anthropic'
const TWO = 'https://two.example/anthropic'
const custom = { slug: 'p', name: 'Mine', preset: null as string | null, label: null, base_url: ONE, models: [{ id: 'm1', context_window: 200000 }], key_set: true, created_at: 'now', updated_at: 'now' }
const minimax = { ...custom, name: 'MiniMax', preset: 'minimax', base_url: 'https://api.minimax.io/anthropic' }
const works = { ok: true, listed: true, models: [{ id: 'listed-model' }] }
const refused = (field: string) => Response.json({ code: 'PROFILE_INVALID', field, message: 'Core text.' }, { status: 400 })
const input = (label: string) => document.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!

describe.each(['en', 'ar'] as const)('in %s', language => {
  const t = agentsMessages[language]
  const page = { en: { edit: 'Edit', add: 'Add provider' }, ar: { edit: 'تعديل', add: 'إضافة مزوّد' } }[language]

  /** The app with one saved provider, and what its test and save routes were sent. */
  async function start(saved: typeof custom, routes: Record<string, Answer> = {}) {
    const core = { saved, tests: [] as Body[], saves: [] as Body[] }
    const record = (sent: Body[], answer: Answer) => async (request: Request) => {
      sent.push(await request.clone().json() as Body)
      return typeof answer === 'function' ? await (answer as (r: Request) => Response | Promise<Response>)(request) : Response.json(answer)
    }
    const person = { name: null, aylul_calls_me: null, language, theme: 'system', updated_at: null } satisfies Person
    const a = app = await startApp('/aylul?settings=providers', {
      ...answers({ person }),
      'GET /api/aylul/agents': { project_id: 'p1', agents: [] },
      'GET /api/aylul/providers': () => Response.json([core.saved]),
      ...routes,
      ...Object.fromEntries(['POST /api/aylul/providers/p/test', 'POST /api/aylul/providers/test'].map(route => [route, record(core.tests, routes[route] ?? works)])),
      ...Object.fromEntries(['PUT /api/aylul/providers/p', 'POST /api/aylul/providers'].map(route => [route, record(core.saves, routes[route] ?? saved)])),
    }, person)
    return { a, core }
  }
  async function edit(saved: typeof custom, routes: Record<string, Answer> = {}) {
    const started = await start(saved, routes)
    await until(() => started.a.button(page.edit)?.disabled === false)
    act(() => started.a.button(page.edit)!.click())
    await until(() => input(t.apiKey) !== null)
    return started
  }
  const button = (name: string) => app!.button(name)!
  const type = (label: string, value: string) => typeInto(input(label), value)
  const press = (name: string) => act(() => button(name).click())
  const pick = (region: string) => act(() => input(region).click())
  const submit = () => act(() => { document.querySelector<HTMLFormElement>('[role="dialog"] form')!.requestSubmit() })
  /** What the key field says about its key, to a screen reader too. */
  const note = () => {
    const id = input(t.apiKey).getAttribute('aria-describedby')
    return id === null ? null : document.getElementById(id)
  }
  const passed = () => app!.text().includes(t.testOkListed)
  const settled = () => act(async () => { await new Promise(resolve => setTimeout(resolve, 30)) })

  it('a new URL asks for its own key, then tests and saves with it in one request', async () => {
    const { a, core } = await edit(custom)
    expect(input(t.apiKey).placeholder).not.toBe('')
    type(t.providerUrlLabel, TWO)
    expect(note()?.textContent).toBe(t.keyElsewhere)
    expect(input(t.apiKey).placeholder).toBe('')
    expect(a.text()).not.toContain(t.apiKeySaved)
    expect(button(t.testConnection).disabled).toBe(true)
    expect(button(t.saveProvider).disabled).toBe(true)
    submit()
    await settled()
    expect([core.tests, core.saves]).toEqual([[], []])

    type(t.apiKey, 'key-two')
    expect(note()).toBeNull()
    press(t.testConnection)
    await until(passed)
    expect(core.tests).toEqual([{ base_url: TWO, api_key: 'key-two' }])
    press(t.saveProvider)
    await until(() => button(page.add) !== undefined)
    expect(core.saves).toEqual([{ command_id: expect.any(String), preset: null, name: 'Mine', base_url: TWO, label: null, models: custom.models, api_key: 'key-two' }])
    expect(a.calls.filter(call => call.endsWith('/key'))).toEqual([])
  })

  it('another region asks for its own key, and the saved region uses the saved one again', async () => {
    const { core } = await edit(minimax)
    pick(t.regionChina)
    expect(note()?.textContent).toBe(t.keyElsewhere)
    expect(button(t.testConnection).disabled).toBe(true)
    expect(button(t.saveProvider).disabled).toBe(true)
    type(t.apiKey, 'key-china')
    press(t.testConnection)
    await until(passed)
    expect(core.tests).toEqual([{ preset: 'minimax-china', api_key: 'key-china' }])

    pick(t.regionInternational)
    expect(note()).toBeNull()
    expect(input(t.apiKey).placeholder).not.toBe('')
    press(t.testConnection)
    await until(passed)
    expect(core.tests[1]).toEqual({ preset: 'minimax' })
    press(t.saveProvider)
    await until(() => core.saves.length === 1)
    expect(core.saves[0]).not.toHaveProperty('api_key')
  })

  it.each(['URL', 'region'])('a tested key does not follow to another %s', async change => {
    const { core } = await edit(change === 'URL' ? custom : minimax)
    type(t.apiKey, 'key-first')
    press(t.testConnection)
    await until(passed)
    if (change === 'URL') type(t.providerUrlLabel, TWO)
    else pick(t.regionChina)
    expect(passed()).toBe(false)
    expect(input('listed-model')).toBeNull()
    expect(button(t.testConnection).disabled).toBe(true)
    expect(button(t.saveProvider).disabled).toBe(true)
    type(t.apiKey, 'key-second')
    press(t.testConnection)
    await until(() => core.tests.length === 2 && passed())
    press(t.saveProvider)
    await until(() => core.saves.length === 1)
    expect([core.tests[1].api_key, core.saves[0].api_key]).toEqual(['key-second', 'key-second'])
  })

  it.each(['URL', 'region'])('a key still being tested does not follow to another %s, and its late answer is ignored', async change => {
    const waiting: { signal: AbortSignal; answer: (response: Response) => void }[] = []
    const { a, core } = await edit(change === 'URL' ? custom : minimax, {
      'POST /api/aylul/providers/p/test': (request: Request) => new Promise<Response>(answer => { waiting.push({ signal: request.signal, answer }) }),
    })
    type(t.apiKey, 'key-first')
    press(t.testConnection)
    await until(() => waiting.length === 1)
    if (change === 'URL') type(t.providerUrlLabel, TWO)
    else pick(t.regionChina)
    expect(waiting[0].signal.aborted).toBe(true)
    expect(input(t.apiKey).value).toBe('')
    expect(note()?.textContent).toBe(t.keyElsewhere)

    type(t.apiKey, 'key-second')
    press(t.testConnection)
    await until(() => waiting.length === 2)
    await act(async () => { waiting[1].answer(Response.json({ ...works, models: [{ id: 'second-model' }] })) })
    await until(passed)
    await act(async () => { waiting[0].answer(Response.json({ ok: false, listed: false, models: [], reason: 'key_refused', status: 401 })) })
    await settled()
    expect(passed()).toBe(true)
    expect(input('second-model')).not.toBeNull()
    expect(a.text()).not.toContain(t.testRefused)
    press(t.saveProvider)
    await until(() => core.saves.length === 1)
    const second = change === 'URL' ? { base_url: TWO } : { preset: 'minimax-china' }
    expect(core.tests[1]).toEqual({ ...second, api_key: 'key-second' })
    expect(core.saves[0]).toMatchObject({ ...second, api_key: 'key-second' })
  })

  it('a new provider says that its tested key was for the previous address', async () => {
    const { core } = await start(custom)
    await until(() => button(page.add) !== undefined)
    press(page.add)
    await until(() => button(t.custom) !== undefined)
    press(t.custom); press(t.next)
    await until(() => input(t.apiKey) !== null)
    type(t.providerNameLabel, 'New'); type(t.providerUrlLabel, ONE); type(t.apiKey, 'key-one')
    press(t.testConnection)
    await until(passed)
    type(t.providerUrlLabel, TWO)
    expect(note()?.textContent).toBe(t.keyDropped)
    type(t.addModelById, 'm1'); press(t.add)
    submit()
    await until(() => core.saves.length === 1)
    expect(core.tests).toEqual([{ base_url: ONE, api_key: 'key-one' }])
    expect(core.saves[0].base_url).toBe(TWO)
    expect(core.saves[0]).not.toHaveProperty('api_key')
  })

  it('a failed save keeps everything typed, and its retry is the same command', async () => {
    let failures = 2
    const { a, core } = await edit(custom, {
      'PUT /api/aylul/providers/p': () => {
        failures -= 1
        if (failures === 1) throw new TypeError('the answer was lost')
        return failures === 0 ? Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Busy.' }, { status: 503 }) : Response.json(custom)
      },
    })
    type(t.providerUrlLabel, TWO); type(t.apiKey, 'key-two'); type(t.label, 'Work')
    for (const sent of [1, 2]) {
      press(t.saveProvider)
      await until(() => core.saves.length === sent && document.querySelector('[role="dialog"] form [role="alert"]') !== null && !button(t.saveProvider)?.disabled)
      expect([input(t.providerUrlLabel).value, input(t.apiKey).value, input(t.label).value]).toEqual([TWO, 'key-two', 'Work'])
      expect(a.text()).not.toContain('key-two')
    }
    press(t.saveProvider)
    await until(() => button(page.add) !== undefined)
    expect(core.saves).toHaveLength(3)
    expect(core.saves[0].api_key).toBe('key-two')
    expect(core.saves[1]).toEqual(core.saves[0])
    expect(core.saves[2]).toEqual(core.saves[0])
  })

  it('an explicit removal frees the address to be saved without a key', async () => {
    const { a, core } = await edit(custom, {
      'DELETE /api/aylul/providers/p/key': () => {
        core.saved = { ...core.saved, key_set: false }
        return new Response(null, { status: 204 })
      },
    })
    type(t.providerUrlLabel, TWO)
    press(t.removeKey)
    await until(() => a.button(t.removeKey) === undefined)
    expect(note()).toBeNull()
    expect(input(t.providerUrlLabel).value).toBe(TWO)
    press(t.saveProvider)
    await until(() => core.saves.length === 1)
    expect(core.saves[0].base_url).toBe(TWO)
    expect(core.saves[0]).not.toHaveProperty('api_key')
  })

  it.each(['save', 'test'])('a form left behind by another says whose the saved key is when its %s is refused', async action => {
    const { core } = await edit(custom, {
      'PUT /api/aylul/providers/p': () => refused('api_key'),
      'POST /api/aylul/providers/p/test': () => refused('api_key'),
    })
    // Another form saved the second address with its key.
    core.saved = { ...custom, base_url: TWO }
    type(t.label, 'Work')
    // An alert is read out as soon as it appears, so a wrong reason must not show even for a moment.
    const reasons = new Set<string>()
    const watch = new MutationObserver(() => { const reason = note()?.textContent; if (reason) reasons.add(reason) })
    watch.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true })
    press(action === 'save' ? t.saveProvider : t.testConnection)
    await until(() => note() !== null)
    await settled()
    watch.disconnect()
    expect([...reasons]).toEqual([t.keyElsewhere])
    expect(note()!.textContent).toBe(t.keyElsewhere)
    expect(note()!.getAttribute('role')).toBe('alert')
    expect([input(t.providerUrlLabel).value, input(t.label).value]).toEqual([ONE, 'Work'])
    const [sent] = action === 'save' ? core.saves : core.tests
    expect(sent.base_url).toBe(ONE)
    expect(sent).not.toHaveProperty('api_key')
    expect(button(t.saveProvider).disabled).toBe(true)
  })

  describe('a saved key refused by a test, whose address cannot be read again,', () => {
    const away = () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Busy.' }, { status: 503 })
    /** The form after that refusal; `list` answers the reads of the saved providers from then on. */
    async function unconfirmed() {
      let list = () => Response.json([custom])
      const { a, core } = await edit(custom, {
        'GET /api/aylul/providers': () => list(),
        'POST /api/aylul/providers/p/test': (request: Request) => request.clone().json().then((body: Body) =>
          body.api_key === undefined ? refused('api_key') : Response.json(works)),
      })
      list = away
      const reasons = new Set<string>()
      const watch = new MutationObserver(() => { const reason = note()?.textContent; if (reason) reasons.add(reason) })
      watch.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true })
      press(t.testConnection)
      await until(() => note() !== null)
      await settled()
      watch.disconnect()
      expect([...reasons]).toEqual([t.keyUnconfirmed])
      expect(note()!.getAttribute('role')).toBe('alert')
      return { a, core, answer: (next: () => Response) => { list = next } }
    }
    const blocked = () => [button(t.testConnection).disabled, button(t.saveProvider).disabled]

    it('is not used for any address until that is checked, and a failed check changes nothing', async () => {
      const { core, answer } = await unconfirmed()
      expect(blocked()).toEqual([true, true])
      submit()
      // Leaving the address and coming back confirms nothing.
      type(t.providerUrlLabel, TWO); type(t.providerUrlLabel, ONE)
      expect(note()?.textContent).toBe(t.keyUnconfirmed)
      expect(blocked()).toEqual([true, true])
      press(t.checkAgain)
      await settled()
      await until(() => button(t.checkAgain)?.disabled === false)
      expect(note()?.textContent).toBe(t.keyUnconfirmed)
      expect(blocked()).toEqual([true, true])
      expect([core.tests.length, core.saves.length]).toEqual([1, 0])

      answer(() => Response.json([{ ...custom, base_url: TWO }]))
      press(t.checkAgain)
      await until(() => note()?.textContent === t.keyElsewhere)
      expect(button(t.checkAgain)).toBeUndefined()
      expect(blocked()).toEqual([true, true])
      expect(input(t.providerUrlLabel).value).toBe(ONE)
    })

    it('is offered again once its address is checked to be the one shown', async () => {
      const { answer } = await unconfirmed()
      answer(() => Response.json([custom]))
      press(t.checkAgain)
      await until(() => note() === null)
      expect(blocked()).toEqual([false, false])
    })

    it('gives way to a new key, which goes with the address shown', async () => {
      const { core } = await unconfirmed()
      type(t.apiKey, 'key-one')
      expect(note()).toBeNull()
      expect(blocked()).toEqual([false, false])
      press(t.testConnection)
      await until(passed)
      press(t.saveProvider)
      await until(() => core.saves.length === 1)
      expect(core.tests[1]).toEqual({ base_url: ONE, api_key: 'key-one' })
      expect(core.saves[0]).toMatchObject({ base_url: ONE, api_key: 'key-one' })
    })
  })

  it('a save without a key gives the address as the reason even when the saved one cannot be read again, until the key is removed', async () => {
    let listed: () => Response = () => Response.json([custom])
    const { a } = await edit(custom, {
      'GET /api/aylul/providers': () => listed(),
      'PUT /api/aylul/providers/p': () => refused('api_key'),
      'DELETE /api/aylul/providers/p/key': () => {
        listed = () => Response.json([{ ...custom, base_url: TWO, key_set: false }])
        return new Response(null, { status: 204 })
      },
    })
    listed = () => Response.json({ code: 'STORAGE_UNAVAILABLE', message: 'Busy.' }, { status: 400 })
    type(t.label, 'Work')
    press(t.saveProvider)
    await until(() => note() !== null)
    expect(note()!.textContent).toBe(t.keyElsewhere)
    await until(() => a.button(t.removeKey)?.matches(':disabled') === false)
    press(t.removeKey)
    await until(() => a.button(t.removeKey) === undefined)
    await settled()
    expect(note()).toBeNull()
    expect(button(t.saveProvider).disabled).toBe(false)
  })

  it.each(['save', 'test'])('a blank key is sent as typed, and its refusal is on the key field after %s', async action => {
    const { a, core } = await edit(custom, {
      'PUT /api/aylul/providers/p': () => refused('api_key'),
      'POST /api/aylul/providers/p/test': () => refused('api_key'),
    })
    type(t.providerUrlLabel, TWO); type(t.apiKey, ' ')
    press(action === 'save' ? t.saveProvider : t.testConnection)
    await until(() => note() !== null)
    expect(note()!.textContent).toBe(t.keyUnusable)
    expect(a.text()).not.toContain('Core text.')
    expect([input(t.providerUrlLabel).value, input(t.apiKey).value]).toEqual([TWO, ' '])
    const [sent] = action === 'save' ? core.saves : core.tests
    expect(sent).toMatchObject({ base_url: TWO, api_key: ' ' })
    type(t.apiKey, 'key-two')
    expect(note()).toBeNull()
  })

  it('repeated clicks send one request', async () => {
    const { core } = await edit(custom)
    act(() => { button(t.testConnection).click(); button(t.testConnection).click() })
    await until(passed)
    act(() => { button(t.saveProvider).click(); button(t.saveProvider).click() })
    await until(() => button(page.add) !== undefined)
    expect([core.tests.length, core.saves.length]).toEqual([1, 1])
  })
})
