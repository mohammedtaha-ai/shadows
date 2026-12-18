// @vitest-environment happy-dom
import {QueryClient,QueryClientProvider} from '@tanstack/react-query'
import {act} from 'react'
import {createRoot} from 'react-dom/client'
import {expect,it,vi,afterEach} from 'vitest'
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
afterEach(()=>{act(()=>root.unmount());client.clear();vi.unstubAllGlobals()})
it('checking and mismatch prevent every route from mounting',async()=>{
 const call=vi.fn().mockResolvedValue(Response.json({core:'2.4',protocols:{api:[2]}}))
 vi.stubGlobal('fetch',call)
 start()
 expect(host.textContent).not.toContain('mounted')
 await settle()
 expect(host.textContent).toContain("Shadows' service (core 2.4) does not match this window. Update or restart Shadows.")
 expect(call).toHaveBeenCalledOnce()
})
it('recovers from unreachable on retry and accepts a legacy 404',async()=>{
 vi.stubGlobal('fetch',vi.fn().mockRejectedValueOnce(new TypeError('offline')).mockResolvedValue(new Response(null,{status:404})))
 start()
 await settle()
 act(()=>host.querySelector('button')!.click())
 await settle()
 expect(host.textContent).toBe('mounted')
})
