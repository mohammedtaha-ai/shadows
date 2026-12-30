// @vitest-environment happy-dom
import {afterEach,beforeEach,describe,it,expect,vi} from 'vitest'
import {act} from 'react'
import {createRoot,type Root} from 'react-dom/client'
import {CompanionControls} from './companion-controls'
import {ApprovalsPanel} from './approvals-panel'
import {SessionsPanel} from './sessions-panel'
import type {AylulState,Session} from '@/desktop'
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
afterEach(async()=>{await act(async()=>root.unmount());host.remove();vi.restoreAllMocks();delete (window as unknown as Record<string,unknown>).__TAURI_INTERNALS__})
describe('native sections',()=>{
 it('malformed companion updates show a local error',async()=>{
  await act(async()=>root.render(<CompanionControls/>));await flush()
  await act(async()=>{listen.mock.calls[0][1]({payload:{revision:'invalid'}})})
  expect(host.textContent).toContain('Unable to synchronize AYLUL')
 })
 it('local activity preserves project and session context before an answer',async()=>{
  const pending=[{id:'one',kind:'request' as const,sessionId:'session-one',project:'C:/work/first',tool:'Read',target:'a.ts',reason:null,proposedRule:null,at:'2026-10-20',held:true},
   {id:'two',kind:'refusal' as const,sessionId:'session-two',project:'C:/work/second',tool:'Bash',target:'npm test',reason:'refused',proposedRule:'Bash(npm test)',at:'2026-10-20',held:true}]
  const state:AylulState={sessions:[],pending,hooksInstalled:true}
  await act(async()=>root.render(<ApprovalsPanel state={state} refresh={async()=>{}}/>))
  for(const text of ['C:/work/first','session-one','C:/work/second','session-two'])expect(host.textContent).toContain(text)
  expect(host.textContent).not.toContain('Approve rule')
 })
 it('a finished turn does not ask for the person, and stands between the working and the ended',async()=>{
  const session=(id:string,state:Session['state']):Session=>({id,agent:'claude_code',project:'C:/work/shadows',state,
   startedAt:'2026-10-20T08:00:00Z',updatedAt:'2026-10-20T09:00:00Z',lastStep:null,lastMessage:null})
  const state:AylulState={pending:[],hooksInstalled:true,sessions:(['ended','idle','running','waiting'] as const).map(value=>session(value,value))}
  await act(async()=>root.render(<SessionsPanel state={state} refresh={async()=>{}}/>))
  const cards=[...host.querySelectorAll('li')]
  expect(cards.map(card=>card.querySelector('code')?.title)).toEqual(['waiting','running','idle','ended'])
  expect(cards.map(card=>card.textContent!.includes('Waiting for you'))).toEqual([true,false,false,false])
 })
 it('sessions stand waiting first, are told apart in one folder, and read as text',async()=>{
  const session=(id:string,state:Session['state'],lastMessage:string|null):Session=>({id,agent:'claude_code',project:'C:/work/shadows',state,
   startedAt:'2026-10-20T08:00:00Z',updatedAt:'2026-10-20T09:00:00Z',lastStep:null,lastMessage})
  const state:AylulState={pending:[],hooksInstalled:true,sessions:[session('aaaaaaaa-1','ended',null),session('bbbbbbbb-2','running','**Done**, see [this](https://example.com) <b>raw</b>'),
   session('cccccccc-3','waiting','**تم** الإصلاح')]}
  await act(async()=>root.render(<SessionsPanel state={state} refresh={async()=>{}}/>))
  const cards=[...host.querySelectorAll('li')]
  expect(cards.map(card=>card.querySelector('code')?.textContent)).toEqual(['cccccccc','bbbbbbbb','aaaaaaaa'])
  expect(cards[1]!.textContent).toContain('Done, see this <b>raw</b>')
  expect(host.querySelector('a, b')).toBeNull()
  expect(cards[0]!.querySelector('dd p')?.getAttribute('dir')).toBe('auto')
 })
 it('long last words are cut until the person asks for the rest',async()=>{
  vi.spyOn(HTMLElement.prototype,'scrollHeight','get').mockReturnValue(200)
  const state:AylulState={pending:[],hooksInstalled:true,sessions:[{id:'one',agent:'claude_code',project:'C:/work/a',state:'waiting',
   startedAt:'2026-10-20T08:00:00Z',updatedAt:'2026-10-20T09:00:00Z',lastStep:null,lastMessage:'A long answer'}]}
  await act(async()=>root.render(<SessionsPanel state={state} refresh={async()=>{}}/>))
  const words=()=>host.querySelector('dd p')!.className
  expect(words()).toContain('line-clamp-2')
  await act(async()=>[...host.querySelectorAll('button')].find(button=>button.textContent==='Show more')!.click())
  expect(words()).not.toContain('line-clamp-2')
  expect(host.textContent).toContain('Show less')
 })
 it('a missing sidecar has a local error without requiring account login',async()=>{
  await act(async()=>root.render(<SessionsPanel state={null} failure="sidecar_unavailable" refresh={async()=>{}}/>))
  expect(host.textContent).toContain('local service is not running')
  expect(invoke).not.toHaveBeenCalled()
 })
})
