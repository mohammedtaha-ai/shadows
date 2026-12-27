import {text} from '../../platform/language.ts';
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
  if(call.phase==='calling')return text('call.calling');
  if(call.phase==='ended')return text('call.ended');
  if(call.muted)return text('call.muted');
  return call.working?text('call.working'):text('call.listening');
}
/** The character during a call: its face, its status and what it says. */
export function presentLive(call:LiveCallView):CompanionPresentation{
  const said=call.problem??call.words;
  return {expression:face(call),statusText:status(call),message:said?{id:'live',text:said}:null};
}
