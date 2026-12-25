import type {LiveCallView} from '../../platform/companion-live.ts';
import type {CompanionPresentation,Expression} from './types.ts';
/** Loud enough to be the person talking, not the room. */
const TALKING=0.22;
function face(call:LiveCallView):Expression{
  if(call.phase==='calling')return 'thinking';
  if(call.phase==='ended')return 'blocked';
  if(call.speaker==='voice')return 'speaking';
  if(!call.muted&&call.speaker==='person'&&call.loudness>TALKING)return 'listening';
  return call.working?'working':'idle';
}
function status(call:LiveCallView):string{
  if(call.phase==='calling')return 'Calling…';
  if(call.phase==='ended')return 'The call ended';
  if(call.muted)return 'Microphone off';
  return call.working?'Working. Keep talking':'Listening';
}
/** The character during a call: its face, its status and what it says. */
export function presentLive(call:LiveCallView):CompanionPresentation{
  const text=call.problem??call.words;
  return {expression:face(call),statusText:status(call),message:text?{id:'live',text}:null};
}
