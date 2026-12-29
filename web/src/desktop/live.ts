// The desktop character's side of a live call: this page tells it how the call stands and hears
// what the person pressed on it.
import {listen} from '@tauri-apps/api/event'
import {nativeCall} from './native'
export interface LiveCallView {
  phase:'calling'|'talking'|'ended';agent:string|null;speaker:'person'|'voice'|null;loudness:number
  working:boolean;muted:boolean;words:string|null;problem:string|null
}
export type LiveRequest='start'|'mute'|'end'
export const showMain=()=>nativeCall<void>('show_main')
export const shareLiveCall=(call:LiveCallView|null)=>nativeCall<void>('share_live_call',{call})
export function onLiveRequest(receive:(request:LiveRequest)=>void):()=>void{
  let disposed=false,off:(()=>void)|undefined
  void listen<unknown>('live-request',event=>{
    if(!disposed&&(event.payload==='start'||event.payload==='mute'||event.payload==='end'))receive(event.payload)
  }).then(dispose=>{if(disposed)dispose();else off=dispose}).catch(()=>{})
  return ()=>{disposed=true;off?.()}
}
