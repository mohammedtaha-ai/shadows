import { expect, it, vi } from 'vitest'
import { readProject } from './inspection-reader'

const api=vi.hoisted(()=>({inspectionPage:vi.fn(),inspectionFile:vi.fn()}))
vi.mock('@/api/code',()=>api)

it('covers more than 1200 files and 16 MiB, accounting for unreadable files',async()=>{
 const entries=Array.from({length:1300},(_,i)=>({kind:'file',path:i+'.dart'}))
 api.inspectionPage.mockImplementation((_id,_signal,after,limit=200)=>{
  const start=Number(after??0)
  return {state:'ready',generation:3,entries:entries.slice(start,start+limit),next:start+limit<entries.length?String(start+limit):null}
 })
 api.inspectionFile.mockImplementation((_id,path)=>path==='0.dart'?{state:'binary'}:
   {state:'text',size:15000,text:' '.repeat(15000)})
 const result=await readProject('sample',new AbortController().signal,()=>{})
 expect(result.total).toBe(1300)
 expect(result.count).toBe(1299)
 expect(result.unreadable).toBe(1)
 expect(result.outside).toBe(0)
})

it('rejects a project changed during reading',async()=>{
 const page={state:'ready',entries:[{kind:'file',path:'x.dart'}]}
 api.inspectionPage.mockResolvedValueOnce({...page,generation:1}).mockResolvedValueOnce({...page,generation:2})
 api.inspectionFile.mockResolvedValueOnce({state:'text',size:1,text:'x'})
 await expect(readProject('sample',new AbortController().signal,()=>{})).rejects.toThrow()
})

it('counts files outside the byte budget separately from unreadable sources',async()=>{
 const entries=Array.from({length:100},(_,i)=>({kind:'file',path:i+'.dart'}))
 api.inspectionPage.mockResolvedValue({state:'ready',generation:1,entries})
 api.inspectionFile.mockImplementation((_id,path)=>({state:'text',size:path==='0.dart'?524289:524288,text:'x'}))
 const result=await readProject('sample',new AbortController().signal,()=>{})
 expect([result.total,result.count,result.unreadable,result.outside]).toEqual([100,96,1,3])
})
it('accounts for test and benchmark sources without mixing them into product findings',async()=>{
 const paths=['src/a.ts','test/a.ts','b.spec.ts','c_test.dart','benchmarks/clock.js','vendor/a.ts','build/a.ts','notes.txt']
 api.inspectionPage.mockResolvedValue({state:'ready',generation:1,entries:paths.map(path=>({kind:'file',path}))})
 api.inspectionFile.mockImplementation((_id,path)=>({state:'text',size:30,text:path==='src/a.ts'?'ok':'try { save() } catch {}'}))
 const r=await readProject('sample',new AbortController().signal,()=>{})
 expect([r.total,r.count,r.supportCount,r.excluded,r.other]).toEqual([5,5,4,2,1])
 expect(r.leads).toEqual([])
 expect(r.supportLeads[0].refs).toContain('benchmarks/clock.js:1')
})
