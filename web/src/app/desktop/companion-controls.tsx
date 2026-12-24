import {useEffect,useState} from 'react'
import {connectCompanion,setCompanionVisible,setCompanionPaused,type CompanionState} from '@/desktop'
import {useMessages} from '@/i18n'
import {desktopMessages} from './messages'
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
    {(error||state?.error)&&<p role="alert">{error||t('companionControlsUnavailable')}</p>}
  </div>
}
