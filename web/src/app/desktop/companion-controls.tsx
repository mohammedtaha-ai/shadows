import {useEffect,useId,useState} from 'react'
import {connectCompanion,setCompanionVisible,setCompanionPaused,type CompanionState} from '@/desktop'
import {useMessages} from '@/i18n'
import {desktopMessages} from './messages'

// The companion window reads the same keys and ids: apps/desktop/src/features/companion/persona.ts.
// The first of each list stands for a missing or unknown choice.
const personaKey='shadows.companion.persona'
const personas=[
  {id:'aylul',label:'personaAylul'},
  {id:'laughing',label:'personaLaughing'},
  {id:'fuming',label:'personaFuming'},
  {id:'automatic',label:'personaAutomatic'},
  {id:'sticker',label:'personaSticker'},
] as const
const successKey='shadows.companion.success'
const successFaces=[
  {id:'laughing',label:'personaLaughing'},
  {id:'sticker',label:'personaSticker'},
] as const
type Option=(typeof personas)[number]|(typeof successFaces)[number]

function readChoice<Id extends string>(key:string,options:readonly {id:Id}[]):Id{
  try{const saved=window.localStorage.getItem(key);return options.find(option=>option.id===saved)?.id??options[0].id}catch{return options[0].id}
}
/** A choice this computer keeps. The companion window and other settings pages follow the storage event. */
function useKeptChoice<Id extends string>(key:string,options:readonly {id:Id}[]){
  const [chosen,setChosen]=useState(()=>readChoice(key,options)),[failed,setFailed]=useState(false)
  useEffect(()=>{
    const changed=(event:StorageEvent)=>{if(event.key===null||event.key===key)setChosen(readChoice(key,options))}
    window.addEventListener('storage',changed)
    return ()=>window.removeEventListener('storage',changed)
  },[key,options])
  function choose(id:Id){
    // An unsaved choice never reaches the companion, so it is not shown as chosen.
    try{window.localStorage.setItem(key,id)}catch{setFailed(true);return}
    setFailed(false);setChosen(id)
  }
  return {chosen,failed,choose}
}
function ChoiceRadios<Id extends Option['id']>({name,options,kept,hint}:{name:string;options:readonly {id:Id;label:Option['label']}[];kept:{chosen:Id;choose:(id:Id)=>void};hint?:string}){
  const t=useMessages(desktopMessages)
  return <div className="mt-2 flex flex-wrap gap-4">
    {options.map(({id,label})=><label key={id} className="flex gap-2"><input type="radio" name={name} value={id} checked={kept.chosen===id} aria-describedby={id==='automatic'?hint:undefined} onChange={()=>kept.choose(id)}/>{t(label)}</label>)}
  </div>
}

/** Which character the desktop companion is drawn as and, for Automatic, how it celebrates. */
function PersonaPicker(){
  const t=useMessages(desktopMessages)
  const persona=useKeptChoice(personaKey,personas),success=useKeptChoice(successKey,successFaces)
  const hint=useId()
  return <>
    <fieldset className="mt-4">
      <legend>{t('companionPersona')}</legend>
      <ChoiceRadios name="companion-persona" options={personas} kept={persona} hint={hint}/>
      <p id={hint} className="mt-2 text-sm text-muted-foreground">{t('personaAutomaticHint')}</p>
      {persona.failed&&<p role="alert">{t('personaSaveFailed')}</p>}
    </fieldset>
    {persona.chosen==='automatic'&&<fieldset className="mt-4">
      <legend>{t('successFace')}</legend>
      <ChoiceRadios name="companion-success" options={successFaces} kept={success}/>
      {success.failed&&<p role="alert">{t('successFaceSaveFailed')}</p>}
    </fieldset>}
  </>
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
