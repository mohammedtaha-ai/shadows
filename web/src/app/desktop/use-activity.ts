import {useState} from 'react'
import {nativeActivityQuery} from '@/api/native-activity'
import {useQuery} from '@tanstack/react-query'
import {getState} from '@/desktop'

/**
 * Poll the native sidecar only while this mounted panel is visible. `state` is its last answer, kept when a
 * later read fails; `failure` is why the last finished read failed. Both are null until the first read ends.
 */
export function useActivity(intervalMs=1000){
  const {data,error,isSuccess,refetch}=useQuery(nativeActivityQuery(getState,intervalMs))
  // Without an answer to keep, React Query forgets the error as the next read starts.
  const [last,setLast]=useState<Error|null>(null)
  const failed=isSuccess?null:error??last
  if(failed!==last)setLast(failed)
  return {state:data??null,failure:failed===null?null:String(failed),refresh:async()=>{await refetch()}}
}
