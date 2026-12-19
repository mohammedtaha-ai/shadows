import {queryOptions,type QueryClient} from '@tanstack/react-query'
import {BUILT_FOR} from './protocols.generated'
import {ApiError,client,DAEMON_URL,unwrap} from './transport'
import type {components} from './schema'

type Version=components['schemas']['Version']
type Answer=Pick<Version,'core'> & {protocols:Partial<Version['protocols']>}
/** `core` is null when Core answers no version at all; `older` says Core is behind this web. */
export type Compatibility={kind:'ok';streams:boolean}|{kind:'mismatch';core:string|null;older:boolean}

// The web reads through these, so a Core without one cannot serve this window.
const REQUIRED=['api','entry_pages'] as const

export function compatibility(answer:Answer|'missing'):Compatibility {
  if(answer==='missing')return {kind:'mismatch',core:null,older:true}
  const supported:Record<string,number>=BUILT_FOR
  const served:Record<string,number[]|undefined>=answer.protocols
  const shares=(name:string)=>Array.isArray(served[name]) && served[name]?.includes(supported[name])===true
  const missing=REQUIRED.find(name=>!shares(name))
  if(missing!==undefined){
    const versions=served[missing] ?? []
    return {kind:'mismatch',core:answer.core,older:versions.every(v=>v<supported[missing])}
  }
  return {kind:'ok',streams:shares('streams')}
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
export function capabilities(cache:QueryClient){
  const answer=cache.getQueryData(versionQuery.queryKey)
  return answer?.kind==='ok' ? answer : undefined
}
