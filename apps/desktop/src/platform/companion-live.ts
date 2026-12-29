// The live call as the main page tells it: the character shows it and asks for it, and holds
// nothing of it.
import {invoke} from '@tauri-apps/api/core';
import {getCurrentWebviewWindow} from '@tauri-apps/api/webviewWindow';
export type LiveCallView={
  phase:'calling'|'talking'|'ended';agent:string|null;speaker:'person'|'voice'|null;loudness:number;
  working:boolean;muted:boolean;words:string|null;problem:string|null;
};
/** News stops when the main page is gone, and the call with it. */
const LOST_MS=4000;
/** How long the reason a call failed stays. */
const PROBLEM_MS=9000;
export function acceptLive(raw:unknown):LiveCallView|null{
  if(raw===null)return null;
  const view=raw as LiveCallView;
  const text=(value:unknown,max:number)=>value===null||typeof value==='string'&&[...value].length<=max;
  if(!view||typeof view!=='object'||!['calling','talking','ended'].includes(view.phase)||![null,'person','voice'].includes(view.speaker)||
    typeof view.loudness!=='number'||!(view.loudness>=0&&view.loudness<=1)||typeof view.working!=='boolean'||typeof view.muted!=='boolean'||
    !text(view.agent,128)||!text(view.words,240)||!text(view.problem,240))throw Error('live_call_invalid');
  return view;
}
export function connectLive(onLive:(view:LiveCallView|null)=>void):()=>void{
  let disposed=false,unlisten:(()=>void)|undefined,timer:ReturnType<typeof setTimeout>|undefined;
  void getCurrentWebviewWindow().listen<unknown>('live-call',event=>{
    if(disposed)return;
    let view:LiveCallView|null;
    try{view=acceptLive(event.payload);}catch{return;}
    clearTimeout(timer);
    onLive(view);
    if(view)timer=setTimeout(()=>onLive(null),view.phase==='ended'?PROBLEM_MS:view.phase==='calling'?30_000:LOST_MS);
  }).then(off=>{if(disposed)off();else unlisten=off;}).catch(()=>{});
  return ()=>{disposed=true;clearTimeout(timer);unlisten?.();};
}
export function requestLive(request:'start'|'mute'|'end'):Promise<void>{return invoke('request_live_call',{request});}
