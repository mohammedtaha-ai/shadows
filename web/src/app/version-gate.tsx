import {Fragment, useEffect, type ReactNode} from 'react'
import {useQuery} from '@tanstack/react-query'
import {versionQuery} from '@/api/version'
import {onReconnected} from '@/stream'
import {UNREAD,useTabSign} from './news/tab-sign'
import {PagePending} from './page-pending'
import {DaemonProblem} from './daemon-status'
import {useMessages} from '@/i18n'
import {sharedMessages} from './shared-messages'

export function VersionGate({children}:{children:ReactNode}){
  const t=useMessages(sharedMessages)
  const {data,error,refetch,isFetching}=useQuery(versionQuery)
  useEffect(()=>{
    const refresh=()=>void refetch({cancelRefetch:false})
    const off=onReconnected(refresh)
    window.addEventListener('online',refresh)
    return ()=>{off();window.removeEventListener('online',refresh)}
  },[refetch])
  // No page is mounted to read what waits, and a bare title would say that nothing does.
  useTabSign(error?UNREAD:null)
  if(error)return <DaemonProblem error={error} retry={()=>void refetch()} retrying={isFetching}/>
  if(!data)return <PagePending/>
  if(data.kind==='mismatch')return <p role="alert" className="p-6">
    {t(data.older ? 'mismatchOlder' : 'mismatchOther',{core:data.core===null ? '' : t('coreNote',{core:data.core})})}
  </p>
  return <Fragment key={JSON.stringify(data)}>{children}</Fragment>
}
