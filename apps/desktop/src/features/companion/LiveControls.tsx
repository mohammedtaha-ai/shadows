import {text} from '../../platform/language.ts';
import React from 'react';
import type {LiveCallView} from '../../platform/companion-live.ts';
const icon=(path:string)=><svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={path}/></svg>;
const MIC='M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3ZM19 10v2a7 7 0 0 1-14 0v-2M12 19v3';
const PHONE='M22 16.9v3a2 2 0 0 1-2.2 2 19.8 19.8 0 0 1-8.6-3.1 19.5 19.5 0 0 1-6-6A19.8 19.8 0 0 1 2.1 4.2 2 2 0 0 1 4.1 2h3a2 2 0 0 1 2 1.700c.1 1 .4 1.9.7 2.800a2 2 0 0 1-.5 2.100L8.1 9.900a16 16 0 0 0 6 6l1.3-1.300a2 2 0 0 1 2.1-.4c.9.3 1.8.6 2.8.7a2 2 0 0 1 1.7 2Z';
export const phoneIcon=()=>icon(PHONE);
/** What stands under the character during a call, where its status is otherwise. */
export function LiveControls({call,status,onMute,onEnd}:{call:LiveCallView;status:string;onMute:()=>void;onEnd:()=>void}){
  return <div className="aylul-live-call" role="group" aria-label={text('call.region')}>
    {call.phase==='talking'&&<button type="button" aria-label={call.muted?text('call.unmute'):text('call.mute')} aria-pressed={call.muted} onClick={onMute}>{icon(call.muted?`${MIC}M3 3l18 18`:MIC)}</button>}
    <span role="status" aria-label={text('desktop.status')}>{status}</span>
    <button type="button" className={call.phase==='ended'?undefined:'aylul-live-end'} aria-label={call.phase==='ended'?text('call.dismiss'):text('call.end')} onClick={onEnd}>{icon(call.phase==='ended'?'M18 6 6 18M6 6l12 12':PHONE)}</button>
  </div>;
}
