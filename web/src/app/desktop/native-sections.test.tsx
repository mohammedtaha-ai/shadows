// @vitest-environment happy-dom
import {afterEach,beforeEach,describe,it,expect,vi} from 'vitest'
import {act} from 'react'
import {createRoot,type Root} from 'react-dom/client'
import {QueryClient,QueryClientProvider} from '@tanstack/react-query'
import {savePersonAnswer} from '@/api/person'
import {I18nProvider} from '@/i18n'
import {CompanionControls} from './companion-controls'
import {ApprovalsPanel} from './approvals-panel'
import {SessionsPanel} from './sessions-panel'
import type {AylulState} from '@/desktop'
const {invoke,listen}=vi.hoisted(()=>({invoke:vi.fn(),listen:vi.fn()}))
vi.mock('./companion-settings',()=>({CompanionSettings:()=>null}))
vi.mock('@tauri-apps/api/core',()=>({invoke}))
vi.mock('@tauri-apps/api/event',()=>({listen}))
let host:HTMLDivElement,root:Root
const auth={state:'signed_in',hasEnrollment:true,principal:{accountId:'account',deviceId:'device',sessionId:'session'},providerLogout:null}
async function flush(){await act(async()=>{await new Promise(resolve=>setTimeout(resolve,0))})}
beforeEach(()=>{
 Object.assign(globalThis,{IS_REACT_ACT_ENVIRONMENT:true})
 Object.assign(window,{__TAURI_INTERNALS__:{}})
 localStorage.clear()
 host=document.createElement('div');document.body.append(host);root=createRoot(host)
 listen.mockReset().mockResolvedValue(()=>{})
 invoke.mockReset().mockImplementation(async(command:string,args?:Record<string,unknown>)=>{
  if(command==='auth_action')return args?.action==='logout'?{...auth,state:'signed_out',principal:null}:auth
  if(command==='companion_state')return {revision:1,visible:false,renderAllowed:false,paused:false,error:'companion_unavailable'}
  if(command==='desktop_connection_config')return null
  if(command==='cancel_login'||command==='hide_main')return
  throw Error('Unexpected command '+command)
 })
})
afterEach(async()=>{await act(async()=>root.unmount());host.remove();vi.unstubAllGlobals();vi.restoreAllMocks();delete (window as unknown as Record<string,unknown>).__TAURI_INTERNALS__})
describe('native sections',()=>{
 it('malformed companion updates show a local error',async()=>{
  await act(async()=>root.render(<CompanionControls/>));await flush()
  await act(async()=>{listen.mock.calls[0][1]({payload:{revision:'invalid'}})})
  expect(host.textContent).toContain('Unable to synchronize AYLUL')
 })
 const picked=()=>host.querySelector<HTMLInputElement>('input[name="companion-persona"]:checked')?.value
 const pick=(id:string)=>act(async()=>host.querySelector<HTMLInputElement>(`input[name="companion-persona"][value="${id}"]`)!.click())
 it('the companion character is AYLUL until one is chosen, and the choice is kept',async()=>{
  await act(async()=>root.render(<CompanionControls/>));await flush()
  expect(picked()).toBe('aylul')
  for(const id of ['laughing','automatic']){
   await pick(id)
   expect(picked()).toBe(id)
   expect(localStorage.getItem('shadows.companion.persona')).toBe(id)
   await act(async()=>root.unmount());root=createRoot(host)
   await act(async()=>root.render(<CompanionControls/>));await flush()
   expect(picked()).toBe(id)
  }
 })
 it('the companion character follows another window and reads an unknown one as AYLUL',async()=>{
  await act(async()=>root.render(<CompanionControls/>));await flush()
  for(const [saved,shown] of [['fuming','fuming'],['someone-else','aylul']]){
   localStorage.setItem('shadows.companion.persona',saved)
   await act(async()=>{window.dispatchEvent(new StorageEvent('storage',{key:'shadows.companion.persona',newValue:saved}))})
   expect(picked()).toBe(shown)
  }
 })
 it('a companion character that cannot be saved is reported and not shown as chosen',async()=>{
  await act(async()=>root.render(<CompanionControls/>));await flush()
  // The whole store is stood in for: happy-dom binds its methods on first use, so a patched prototype goes unseen.
  vi.stubGlobal('localStorage',{getItem:()=>null,setItem:()=>{throw new DOMException('full','QuotaExceededError')}})
  await pick('fuming')
  expect(picked()).toBe('aylul')
  expect(host.textContent).toContain('Unable to save the companion character')
 })
 it('the companion characters are named and Automatic is explained in Arabic',async()=>{
  const client=new QueryClient({defaultOptions:{queries:{staleTime:Infinity,retry:false}}})
  await savePersonAnswer(client,{name:null,aylul_calls_me:null,language:'ar',theme:'system',updated_at:null})
  await act(async()=>root.render(<QueryClientProvider client={client}><I18nProvider><CompanionControls/></I18nProvider></QueryClientProvider>));await flush()
  const group=host.querySelector('fieldset')!
  expect(group.querySelector('legend')?.textContent).toBe('شخصية الرفيق')
  expect([...group.querySelectorAll('label')].map(label=>label.textContent)).toEqual(['AYLUL','ضحكة','عصبي','تلقائي','ملصق الضحكة'])
  const hint=group.querySelector('input[value="automatic"]')!.getAttribute('aria-describedby')!
  expect(document.getElementById(hint)?.textContent).toMatch(/^التلقائي يتبع العمل/)
  await pick('automatic')
  const success=host.querySelectorAll('fieldset')[1]
  expect(success.querySelector('legend')?.textContent).toBe('عند جهوز الرد')
  expect([...success.querySelectorAll('label')].map(label=>label.textContent)).toEqual(['ضحكة','ملصق الضحكة'])
 })
 it('Automatic alone offers how to celebrate, and that choice is kept apart from the character',async()=>{
  const celebrates=()=>host.querySelector<HTMLInputElement>('input[name="companion-success"]:checked')?.value
  const saved=()=>['persona','success'].map(key=>localStorage.getItem('shadows.companion.'+key))
  await act(async()=>root.render(<CompanionControls/>));await flush()
  await pick('sticker')
  expect(celebrates()).toBeUndefined()
  await pick('automatic')
  expect(celebrates()).toBe('laughing')
  await act(async()=>host.querySelector<HTMLInputElement>('input[name="companion-success"][value="sticker"]')!.click())
  expect(celebrates()).toBe('sticker')
  expect(saved()).toEqual(['automatic','sticker'])
  await pick('aylul')
  expect(celebrates()).toBeUndefined()
  expect(saved()).toEqual(['aylul','sticker'])
  await pick('automatic')
  expect(celebrates()).toBe('sticker')
  localStorage.setItem('shadows.companion.success','laughing')
  await act(async()=>{window.dispatchEvent(new StorageEvent('storage',{key:'shadows.companion.success',newValue:'laughing'}))})
  expect(celebrates()).toBe('laughing')
 })
 it('local activity preserves project and session context before an answer',async()=>{
  const pending=[{id:'one',kind:'request' as const,sessionId:'session-one',project:'C:/work/first',tool:'Read',target:'a.ts',reason:null,proposedRule:null,at:'2026-10-20',held:true},
   {id:'two',kind:'refusal' as const,sessionId:'session-two',project:'C:/work/second',tool:'Bash',target:'npm test',reason:'refused',proposedRule:'Bash(npm test)',at:'2026-10-20',held:true}]
  const state:AylulState={sessions:[],pending,hooksInstalled:true}
  await act(async()=>root.render(<ApprovalsPanel state={state} refresh={async()=>{}}/>))
  for(const text of ['C:/work/first','session-one','C:/work/second','session-two'])expect(host.textContent).toContain(text)
  expect(host.textContent).not.toContain('Approve rule')
 })
 it('a missing sidecar has a local error without requiring account login',async()=>{
  await act(async()=>root.render(<SessionsPanel state={null} refresh={async()=>{}}/>))
  expect(host.textContent).toContain('local service is not running')
  expect(invoke).not.toHaveBeenCalled()
 })
})
