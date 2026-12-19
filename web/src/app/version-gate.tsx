import {Fragment, useEffect, type ReactNode} from 'react'
import {useQuery} from '@tanstack/react-query'
import {versionQuery} from '@/api/version'
import {onReconnected} from '@/stream'
import {PagePending} from './page-pending'
import {DaemonProblem} from './daemon-status'

export function VersionGate({children}:{children:ReactNode}){
  const {data,error,refetch,isFetching}=useQuery(versionQuery)
  useEffect(()=>{
    const refresh=()=>void refetch({cancelRefetch:false})
    const off=onReconnected(refresh)
    window.addEventListener('online',refresh)
    return ()=>{off();window.removeEventListener('online',refresh)}
  },[refetch])
  if(error)return <DaemonProblem error={error} retry={()=>void refetch()} retrying={isFetching}/>
  if(!data)return <PagePending/>
  if(data.kind==='mismatch')return <p role="alert" className="p-6">
    Shadows' service{data.core===null ? '' : ` (core ${data.core})`} {data.older ? 'is older than' : 'does not match'} this window. Update or restart Shadows.
  </p>
  return <Fragment key={JSON.stringify(data)}>{children}</Fragment>
}
