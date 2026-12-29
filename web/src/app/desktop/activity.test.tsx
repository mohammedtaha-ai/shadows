// @vitest-environment happy-dom
import {QueryClient,QueryClientProvider} from '@tanstack/react-query'
import {act} from 'react'
import {createRoot,type Root} from 'react-dom/client'
import {afterEach,beforeEach,expect,it,vi} from 'vitest'
import type {AylulState} from '@/desktop'
import {Activity} from './activity'

const {invoke}=vi.hoisted(()=>({invoke:vi.fn()}))
vi.mock('@tauri-apps/api/core',()=>({invoke}))

type Read={promise:Promise<AylulState>;resolve:(state:AylulState)=>void;reject:(code:string)=>void}
function pendingRead():Read{
  let resolve!:Read['resolve'],reject!:Read['reject']
  const promise=new Promise<AylulState>((yes,no)=>{resolve=yes;reject=no})
  return {promise,resolve,reject}
}
const NOT_RUNNING='local service is not running',NO_ANSWER='local service did not answer'
const answer:AylulState={pending:[],hooksInstalled:true,sessions:[{id:'one',agent:'claude_code',project:'C:/work/shadows',state:'running',
  startedAt:'2026-10-20T08:00:00Z',updatedAt:'2026-10-20T09:00:00Z',lastStep:null,lastMessage:null}]}
let host:HTMLDivElement,root:Root,reads:Read[]
const text=()=>host.textContent!
const loading=()=>host.querySelector('[aria-busy=true]')!==null
/** Ends the read under way and lets the page show the outcome. */
const settle=(end:(read:Read)=>void)=>act(async()=>{end(reads.at(-1)!);await vi.advanceTimersByTimeAsync(10)})
/** Moves to the next poll, whose read stays under way. */
const nextRead=()=>act(async()=>{await vi.advanceTimersByTimeAsync(1100)})

beforeEach(async()=>{
  vi.useFakeTimers()
  Object.assign(globalThis,{IS_REACT_ACT_ENVIRONMENT:true});Object.assign(window,{__TAURI_INTERNALS__:{}})
  reads=[]
  invoke.mockReset().mockImplementation(()=>{const read=pendingRead();reads.push(read);return read.promise})
  host=document.createElement('div');document.body.append(host);root=createRoot(host)
  await act(async()=>root.render(<QueryClientProvider client={new QueryClient()}><Activity/></QueryClientProvider>))
})
afterEach(async()=>{await act(async()=>root.unmount());host.remove();vi.useRealTimers();delete (window as unknown as Record<string,unknown>).__TAURI_INTERNALS__})

it('the first read shows loading, not a missing service',async()=>{
  expect(loading()).toBe(true)
  expect(text()).not.toContain(NOT_RUNNING)
  await settle(read=>read.resolve(answer))
  expect(loading()).toBe(false)
  expect(text()).toContain('shadows')
})
it('a failed read says why, and keeps saying it while the next read is under way',async()=>{
  await settle(read=>read.reject('sidecar_unavailable'))
  expect(text()).toContain(NOT_RUNNING)
  await nextRead()
  expect(reads).toHaveLength(2)
  expect(text()).toContain(NOT_RUNNING)
  expect(loading()).toBe(false)
  await settle(read=>read.resolve(answer))
  expect(text()).not.toContain(NOT_RUNNING)
})
it('a read that fails after an answer keeps the answer and says why it is old',async()=>{
  await settle(read=>read.resolve(answer))
  await nextRead()
  await settle(read=>read.reject('sidecar_timeout'))
  expect(text()).toContain(NO_ANSWER)
  expect(text()).toContain('shadows')
  await nextRead()
  await settle(read=>read.resolve(answer))
  expect(text()).not.toContain(NO_ANSWER)
})
