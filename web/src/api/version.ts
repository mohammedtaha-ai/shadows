import {queryOptions,useQuery,type QueryClient} from '@tanstack/react-query'
import {BUILT_FOR} from './protocols.generated'
import {ApiError,client,DAEMON_URL,unwrap} from './transport'
import type {components} from './schema'

type Version=components['schemas']['Version']
type Answer=Pick<Version,'core'> & {protocols:Partial<Version['protocols']>}
export type Compatibility={kind:'ok';streams:boolean;entryPages:boolean}|{kind:'older-core'}|{kind:'mismatch';core:string}

export function compatibility(answer:Answer|'missing'):Compatibility {
  if(answer==='missing')return {kind:'older-core'}
  const supported:Record<string,number>=BUILT_FOR
  const served:Record<string,number[]|undefined>=answer.protocols
  const shares=(name:string)=>Array.isArray(served[name]) && served[name]?.includes(supported[name])===true
  if(!shares('api'))return {kind:'mismatch',core:answer.core}
  return {kind:'ok',streams:shares('streams'),entryPages:shares('entry_pages')}
}

export const versionQuery=queryOptions({
  queryKey:['version',DAEMON_URL] as const,
  staleTime:Infinity,retry:false,networkMode:'always',
  queryFn:async({signal}):Promise<Compatibility>=>{
    try{return compatibility(await unwrap(client.GET('/api/version',{signal})))}
    catch(error){
      if(error instanceof ApiError && 'status' in error.problem && error.problem.status===404)return compatibility('missing')
      throw error
    }
  },
})
export function useCompatibility(){
  return useQuery({...versionQuery,enabled:false}).data
}
export function capabilities(cache:QueryClient){
  const answer=cache.getQueryData(versionQuery.queryKey)
  return answer?.kind==='ok' ? answer : undefined
}
