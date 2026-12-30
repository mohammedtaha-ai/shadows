import {named,text} from '../../platform/language.ts';
import React from 'react';
import {CompanionCanvas} from './CompanionCanvas';
import {SpeechBubble} from './SpeechBubble';
import {DEFAULT_SETTINGS,outfitOf} from './catalog.ts';
import type {MotionInput} from './types.ts';
import {connectCompanion,dragCompanion,openMainFromCompanion,reportCompanionFailure,setCompanionInput,setCompanionPanel,selectCompanionAgent,type MainTarget,type CompanionState} from '../../platform/companion';
import {createDesktopGesture} from './desktop-gesture.ts';
import {createNativePresentation} from './native-presentation.ts';
import {CompanionComposer} from './CompanionComposer';
import {CompanionPanel} from './panel/CompanionPanel';
import {createTones} from './audio.ts';
import {LiveControls,phoneIcon} from './LiveControls';
import {presentLive} from './live-presentation.ts';
import {connectLive,requestLive,type LiveCallView} from '../../platform/companion-live.ts';
import './desktop.css';
/** A call asked for and not heard of by now was not heard at all. */
const ANSWER_MS=15_000,NO_ANSWER=text('call.noAnswer');
export function DesktopCompanion():React.JSX.Element {
  const [state,setState]=React.useState<CompanionState|null>(null),[ready,setReady]=React.useState(false),[error,setError]=React.useState(''),[canvasError,setCanvasError]=React.useState('');
  const owner=React.useRef(createNativePresentation());
  const tones=React.useRef<ReturnType<typeof createTones>|null>(null);
  const [sound,setSound]=React.useState(false),[soundPending,setSoundPending]=React.useState(false),[selecting,setSelecting]=React.useState(false);
  React.useEffect(()=>{tones.current=createTones();return()=>{tones.current?.dispose();tones.current=null;};},[]);
  const [presentation,setPresentation]=React.useState(()=>owner.current.read(Date.now()));
  const [call,setCall]=React.useState<LiveCallView|null>(null);
  const unanswered=React.useRef<ReturnType<typeof setTimeout>>(undefined);
  React.useEffect(()=>{
    const disconnect=connectLive(view=>{clearTimeout(unanswered.current);if(view)setError(shown=>shown===NO_ANSWER?'':shown);setCall(view);});
    return ()=>{clearTimeout(unanswered.current);disconnect();};
  },[]);
  const inCall=React.useRef(false);
  React.useEffect(()=>{inCall.current=call!==null;},[call]);
  const previousPresentation=React.useRef(presentation);
  React.useEffect(()=>{
    const previous=previousPresentation.current;
    previousPresentation.current=presentation;
    // No tone sounds over a call.
    if(!inCall.current&&previous.expression!==presentation.expression&&
      previous.statusText!=='Waiting for you'&&presentation.statusText!=='Waiting for you'){
      tones.current?.play(presentation.expression==='success'?'success':'state');
    }
  },[presentation]);
  const alertRevision=state?.panel.waiting.alertRevision??0;
  const lastAlert=React.useRef<number|null>(null);
  React.useEffect(()=>{
    if(state===null)return;
    const previous=lastAlert.current;
    lastAlert.current=Math.max(previous??0,alertRevision);
    if(!inCall.current&&previous!==null&&alertRevision>previous)tones.current?.play('state');
  },[state,alertRevision]);
  const gestures=React.useMemo(()=>createDesktopGesture({drag:dragCompanion,open:()=>setCompanionPanel(true).then(()=>{}),fail:setError}),[]);
  React.useEffect(()=>()=>gestures.dispose(),[gestures]);
  React.useEffect(()=>{if(ready)return connectCompanion(setState,setError,true);},[ready]);
  React.useEffect(()=>{if(canvasError)void reportCompanionFailure().catch(()=>setError(text('desktop.reportFailed')));},[canvasError]);
  React.useEffect(()=>{
    owner.current.receive(state?.presence,Date.now());
    let timer:ReturnType<typeof setTimeout>|undefined;
    const refresh=()=>{
      clearTimeout(timer);
      const now=Date.now(),value=owner.current.read(now);
      setPresentation(value);
      if(value.message)timer=setTimeout(refresh,Math.max(1,owner.current.deadline()-now));
    };
    refresh();document.addEventListener('visibilitychange',refresh);
    return ()=>{clearTimeout(timer);document.removeEventListener('visibilitychange',refresh);};
  },[state?.presence]);
  const shown=call?presentLive(call):presentation;
  const input:MotionInput={color:state?.color,viewport:{width:0,height:0,dpr:1},presentation:shown,...(call?{voice:call.speaker==='voice'?call.loudness:0}:{}),settings:DEFAULT_SETTINGS,outfit:outfitOf(state?.outfit),scene:'studio',pointer:null,direction:null,perch:null};
  const point=(event:React.PointerEvent)=>({pointerId:event.pointerId,button:event.button,x:event.clientX,y:event.clientY});
  const setInput=(open:boolean)=>{void setCompanionInput(open).catch(()=>setError(text('desktop.inputFailed')));};
  const composer=state?.composer;
  const panel=state?.panel;
  React.useEffect(()=>{if(!panel?.open)return;const escape=(event:KeyboardEvent)=>{if(event.key==='Escape'){event.preventDefault();void setCompanionPanel(false).catch(()=>setError(text('desktop.closeFailed')));}};document.addEventListener('keydown',escape);return()=>document.removeEventListener('keydown',escape);},[panel?.open]);
  const navigate=(target:MainTarget)=>{void openMainFromCompanion(target).catch(()=>setError(text('desktop.mainFailed')));};
  const select=(agent:string)=>{setSelecting(true);setError('');void selectCompanionAgent(agent).catch(()=>setError(text('desktop.selectFailed'))).finally(()=>setSelecting(false));};
  const callAgent=()=>{
    setError('');
    // The main page answers at once with a call on its way; silence means it is not there.
    setCall({phase:'calling',agent:null,speaker:null,loudness:0,working:false,muted:false,words:null,problem:null});
    void setCompanionPanel(false).catch(()=>{});
    clearTimeout(unanswered.current);
    unanswered.current=setTimeout(()=>{setCall(null);setError(NO_ANSWER);},ANSWER_MS);
    void requestLive('start').catch(()=>{clearTimeout(unanswered.current);setCall(null);setError(text('call.startFailed'));});
  };
  const endCall=()=>{clearTimeout(unanswered.current);setCall(null);void requestLive('end').catch(()=>setError(text('call.endFailed')));};
  const muteCall=()=>{void requestLive('mute').catch(()=>setError(text('call.muteFailed')));};
  // The same test the message box makes: without an assistant there is nobody to call.
  const bound=Boolean(composer?.scope&&composer.context);
  const callName=bound?text('desktop.call'):text('desktop.callChoose');
  const status=named('status',presentation.statusText,presentation.statusText);
  const chooseAgent=()=>{void openMainFromCompanion().catch(()=>setError(text('desktop.mainFailed')));};
  const toggleSound=()=>{if(sound){tones.current?.disable();setSound(false);return;}setSoundPending(true);void tones.current?.enable().then(()=>setSound(true)).catch(()=>setError(text('desktop.soundFailed'))).finally(()=>setSoundPending(false));};
  return <div className={`aylul-desktop${composer?.open?' aylul-input-open':''}${panel?.open?' aylul-panel-open':''}`}>
   <div className="aylul-artwork" onPointerDown={event=>{if(event.button===0){event.currentTarget.setPointerCapture(event.pointerId);gestures.down(point(event));}}} onPointerMove={event=>gestures.move(point(event))} onPointerUp={event=>gestures.up(point(event))} onPointerCancel={()=>gestures.cancel()} onLostPointerCapture={()=>gestures.cancel()} onClickCapture={event=>{event.preventDefault();event.stopPropagation();}} onKeyDown={event=>{if(event.key==='Enter'||event.key===' '){event.preventDefault();void setCompanionPanel(true).catch(()=>setError(text('desktop.openFailed')));}}}>
    {canvasError?<p role="alert">{canvasError}</p>:<CompanionCanvas input={input} paused={state?.paused??false} renderAllowed={state?.renderAllowed??false} onReady={()=>setReady(true)} onFailure={setCanvasError} actionLabel={text('desktop.canvas')}/>}
   </div>
    {!canvasError&&<><SpeechBubble message={shown.message} compact/>
     {call?<LiveControls call={call} status={shown.statusText} onMute={muteCall} onEnd={endCall}/>:<div className="aylul-status-row">
       <button type="button" className="aylul-live-status" aria-label={text('desktop.talk')} aria-expanded={composer?.open??false} onClick={()=>setInput(!composer?.open)}><span role="status" aria-label={text('desktop.status')} title={status}>{status}</span></button>
       {composer&&<button type="button" className="aylul-status-call" aria-label={callName} title={callName} onClick={bound?callAgent:chooseAgent}>{phoneIcon()}</button>}
     </div>}
     {composer&&<CompanionComposer key={composer.scope??'unbound'} view={composer} busy={['thinking','working','speaking'].includes(presentation.expression)} onClose={()=>setInput(false)}/>}
    </>}
    {!canvasError&&panel?.open&&<CompanionPanel panel={panel} status={status} onClose={()=>{void setCompanionPanel(false).catch(()=>setError(text('desktop.closeFailed')));}} onNavigate={navigate} onChat={()=>setInput(true)} onCall={callAgent} inCall={call!==null} onSelect={select} selecting={selecting} sound={sound} soundPending={soundPending} onSound={toggleSound} error={error}/>}
    {!canvasError&&!panel?.open&&error&&<p className="aylul-operation-error" role="alert">{error}</p>}
  </div>;
}
