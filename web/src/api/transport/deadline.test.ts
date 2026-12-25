import {afterEach,expect,it,vi} from 'vitest'
import api from '../../../../api/openapi.json'
import {deadlineFor} from './deadline'
import {client,unwrap} from './index'
afterEach(()=>vi.unstubAllGlobals())
it('matches every operation in the daemon contract',()=>{
  for(const [path,methods] of Object.entries(api.paths)){
    for(const [method,operation] of Object.entries(methods)){
      const expected=(operation as Record<string,unknown>)['x-shadows-timeout-ms']??null
      expect(deadlineFor(method.toUpperCase(),path.replaceAll(/\{[^}]+\}/g,'123')),path).toBe(expected)
    }
  }
})
it('an operation the table does not name is still asked, and only the console hears of it',async()=>{
  const said=vi.spyOn(console,'error').mockImplementation(()=>{})
  vi.stubGlobal('fetch',async()=>Response.json({ok:true}))
  await expect(unwrap(client.GET('/api/not-in-the-table' as '/api/projects'))).resolves.toEqual({ok:true})
  expect(said).toHaveBeenCalledOnce()
  said.mockRestore()
})
it('abort is silent and timeout is typed',async()=>{
  const abort=new AbortController()
  abort.abort()
  const fetch=vi.fn()
  vi.stubGlobal('fetch',fetch)
  await expect(unwrap(client.GET('/api/projects',{signal:abort.signal}))).rejects.toMatchObject({name:'AbortError'})
  expect(fetch).not.toHaveBeenCalled()
  fetch.mockRejectedValueOnce(new DOMException('expired','TimeoutError'))
  await expect(unwrap(client.GET('/api/projects'))).rejects.toMatchObject({method:'GET',problem:{kind:'timeout'}})
  fetch.mockResolvedValueOnce(Response.json({code:'REQUEST_TIMEOUT',message:'timed out'},{status:504}))
  await expect(unwrap(client.GET('/api/projects'))).rejects.toMatchObject({method:'GET',problem:{kind:'daemon',status:504}})
  const broken=new Response(new ReadableStream({
    start(controller){controller.error(new DOMException('expired','TimeoutError'))},
  }))
  fetch.mockResolvedValueOnce(broken)
  await expect(unwrap(client.GET('/api/projects'))).rejects.toMatchObject({problem:{kind:'timeout'}})
})
it('reads Retry-After seconds and dates',async()=>{
  for(const [header,ms] of [['5',5000],['-1',undefined],['1.5',undefined],[new Date(0).toUTCString(),0]] as const){
    vi.stubGlobal('fetch',async()=>new Response('wait',{status:429,headers:{'Retry-After':header}}))
    await expect(unwrap(client.GET('/api/projects'))).rejects.toMatchObject({method:'GET',retryAfterMs:ms})
  }
})
