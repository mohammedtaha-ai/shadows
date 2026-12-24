import {useEffect,useId,useState} from 'react'
import {connectCompanion,setCompanionVisible,setCompanionPaused,type CompanionState} from '@/desktop'
import {useMessages} from '@/i18n'
import {desktopMessages} from './messages'

// The companion window reads the same key and ids: apps/desktop/src/features/companion/persona.ts.
const personaKey='shadows.companion.persona'
const personas=[
  {id:'aylul',label:'personaAylul'},
  {id:'laughing',label:'personaLaughing'},
  {id:'fuming',label:'personaFuming'},
  {id:'automatic',label:'personaAutomatic'},
] as const
type PersonaId=(typeof personas)[number]['id']
function readPersona():PersonaId{
  try{const saved=window.localStorage.getItem(personaKey);return personas.find(persona=>persona.id===saved)?.id??'aylul'}catch{return 'aylul'}
}

/** Which character the desktop companion is drawn as. The companion window follows the storage event. */
function PersonaPicker(){
  const t=useMessages(desktopMessages)
  const [chosen,setChosen]=useState(readPersona),[failed,setFailed]=useState(false)
  const hint=useId()
  useEffect(()=>{
    const changed=(event:StorageEvent)=>{if(event.key===null||event.key===personaKey)setChosen(readPersona())}
    window.addEventListener('storage',changed)
    return ()=>window.removeEventListener('storage',changed)
  },[])
  function choose(id:PersonaId){
    // An unsaved choice never reaches the companion, so it is not shown as chosen.
    try{window.localStorage.setItem(personaKey,id)}catch{setFailed(true);return}
    setFailed(false);setChosen(id)
  }
  return <fieldset className="mt-4">
    <legend>{t('companionPersona')}</legend>
    <div className="mt-2 flex flex-wrap gap-4">
      {personas.map(({id,label})=><label key={id} className="flex gap-2"><input type="radio" name="companion-persona" value={id} checked={chosen===id} aria-describedby={id==='automatic'?hint:undefined} onChange={()=>choose(id)}/>{t(label)}</label>)}
    </div>
    <p id={hint} className="mt-2 text-sm text-muted-foreground">{t('personaAutomaticHint')}</p>
    {failed&&<p role="alert">{t('personaSaveFailed')}</p>}
  </fieldset>
}

export function CompanionControls(){
  const t=useMessages(desktopMessages)
  const [state,setState]=useState<CompanionState|null>(null),[error,setError]=useState(''),[busy,setBusy]=useState(false)
  const receive=(value:CompanionState)=>setState(current=>!current||value.revision>current.revision?value:current)
  useEffect(()=>connectCompanion(receive,setError),[])
  async function act(work:()=>Promise<CompanionState>){
    setBusy(true);setError('')
    try{receive(await work())}catch{setError(t('companionUpdateFailed'))}finally{setBusy(false)}
  }
  return <div><p role="status">{state?.error?t('companionUnavailable'):state?.visible?t('companionVisible'):state?t('companionHidden'):t('companionConnecting')}</p>
    <div className="mt-3 grid gap-3">
      <label className="flex gap-2"><input type="checkbox" role="switch" checked={state?.visible??false} disabled={busy||state===null} onChange={event=>{void act(()=>setCompanionVisible(event.target.checked))}}/>{t('showOnDesktop')}</label>
      <label className="flex gap-2"><input type="checkbox" role="switch" checked={state!==null&&!state.paused} disabled={busy||state===null} onChange={event=>{void act(()=>setCompanionPaused(!event.target.checked))}}/>{t('motion')}</label>
      {state?.error&&<button disabled={busy} onClick={()=>{void act(()=>setCompanionVisible(true))}}>{t('retryAylul')}</button>}
    </div>
    <PersonaPicker/>
    {(error||state?.error)&&<p role="alert">{error||t('companionControlsUnavailable')}</p>}
  </div>
}
