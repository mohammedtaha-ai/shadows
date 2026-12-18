import { QueryClient } from '@tanstack/react-query'
import { afterEach, expect, it, vi } from 'vitest'
import { ApiError, retryLost, retryDelayMs, requestDefaults } from './error'
import { sessionQuery } from './sessions'

afterEach(()=>{vi.useRealTimers();vi.unstubAllGlobals()})
const failure = (status:number,retryAfterMs?:number,method='GET') =>
  new ApiError({kind:'http',status,body:''},'failure',{method,retryAfterMs})

it('a read retries once at 2s', async()=>{
  vi.useFakeTimers()
  const client=new QueryClient({defaultOptions:requestDefaults})
  const get=vi.fn().mockRejectedValueOnce(failure(503)).mockResolvedValue(42)
  const result=client.fetchQuery({queryKey:['read'],queryFn:get,retry:retryLost})
  await vi.advanceTimersByTimeAsync(1999)
  expect(get).toHaveBeenCalledTimes(1)
  await vi.advanceTimersByTimeAsync(1)
  await expect(result).resolves.toBe(42)
  expect(retryLost(1,failure(503))).toBe(false)
  expect(retryDelayMs(0,failure(503))).toBe(2000)
  client.clear()
})
it('retries transient reads only, respecting valid rate limits',()=>{
  for(const status of [400,401,403,404,409,422,429,500])expect(retryLost(0,failure(status))).toBe(false)
  for(const status of [502,503,504]) expect(retryLost(0,failure(status))).toBe(true)
  expect(retryLost(0,failure(429,30000))).toBe(true)
  expect(retryLost(0,failure(429,30001))).toBe(false)
  expect(retryDelayMs(0,failure(429,6000))).toBe(6000)
  expect(retryLost(0,failure(504,0,'POST'))).toBe(false)
  expect(retryLost(0,new ApiError({kind:'timeout'},'lost'))).toBe(false)
})
it('a POST wrapped in useQuery never auto-retries',async()=>{
  const client=new QueryClient({defaultOptions:requestDefaults})
  const call=vi.fn().mockRejectedValue(new TypeError('Failed to fetch'))
  vi.stubGlobal('fetch',call)
  await expect(client.fetchQuery({...sessionQuery('t'),retry:retryLost})).rejects.toMatchObject({method:'POST'})
  expect(call).toHaveBeenCalledTimes(1)
  client.clear()
})
