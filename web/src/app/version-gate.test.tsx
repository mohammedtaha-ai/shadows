// @vitest-environment happy-dom
import {QueryClient,QueryClientProvider} from '@tanstack/react-query'
import {act} from 'react'
import {createRoot} from 'react-dom/client'
import {expect,it,vi,afterEach} from 'vitest'
import {BUILT_FOR} from '@/api/protocols.generated'
import {capabilities} from '@/api/version'
import {VersionGate} from './version-gate'

Object.assign(globalThis,{IS_REACT_ACT_ENVIRONMENT:true})
const host=document.createElement('div')
const client=new QueryClient()
let root:ReturnType<typeof createRoot>
function start(){
 root=createRoot(host)
 act(()=>root.render(<QueryClientProvider client={client}><VersionGate>mounted</VersionGate></QueryClientProvider>))
}
async function settle(){await act(async()=>{await new Promise(r=>setTimeout(r,25))})}
const answering=(protocols:Record<string,number[]>)=>vi.fn().mockResolvedValue(Response.json({product:'shadows',core:'0.9',protocols}))
afterEach(()=>{act(()=>root.unmount());client.clear();vi.unstubAllGlobals()})
it('checking and mismatch prevent every route from mounting',async()=>{
 const call=vi.fn().mockResolvedValue(Response.json({core:'2.4',protocols:{api:[BUILT_FOR.api+1]}}))
 vi.stubGlobal('fetch',call)
 start()
 expect(host.textContent).not.toContain('mounted')
 await settle()
 expect(host.textContent).toContain("Shadows' service (core 2.4) does not match this window. Update or restart Shadows.")
 expect(call).toHaveBeenCalledOnce()
})
it('recovers from unreachable on retry and refuses a Core with no version route',async()=>{
 vi.stubGlobal('fetch',vi.fn().mockRejectedValueOnce(new TypeError('offline')).mockResolvedValue(new Response(null,{status:404})))
 start()
 await settle()
 act(()=>host.querySelector('button')!.click())
 await settle()
 expect(host.textContent).toBe("Shadows' service is older than this window. Update or restart Shadows.")
})
it('refuses a Core that shares no entry_pages version',async()=>{
 vi.stubGlobal('fetch',answering({api:[BUILT_FOR.api],events:[BUILT_FOR.events],streams:[BUILT_FOR.streams]}))
 start()
 await settle()
 expect(host.textContent).toBe("Shadows' service (core 0.9) is older than this window. Update or restart Shadows.")
})
// Without the streams capability each key opens its own route (multiplex-source.test.ts).
it('a Core without streams mounts on the per-key routes',async()=>{
 vi.stubGlobal('fetch',answering({api:[BUILT_FOR.api],entry_pages:[BUILT_FOR.entry_pages],events:[BUILT_FOR.events]}))
 start()
 await settle()
 expect(host.textContent).toBe('mounted')
 expect(capabilities(client)).toEqual({kind:'ok',streams:false})
})
