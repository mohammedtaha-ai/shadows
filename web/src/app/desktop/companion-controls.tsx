import { tr } from '@/i18n'
import {useEffect,useState} from 'react'
import {connectCompanion,setCompanionVisible,setCompanionPaused,type CompanionState} from '@/desktop'
export function CompanionControls(){
  const [state,setState]=useState<CompanionState|null>(null),[error,setError]=useState(''),[busy,setBusy]=useState(false)
  const receive=(value:CompanionState)=>setState(current=>!current||value.revision>current.revision?value:current)
  useEffect(()=>connectCompanion(receive,setError),[])
  async function act(work:()=>Promise<CompanionState>){
    setBusy(true);setError('')
    try{receive(await work())}catch{setError(tr('desktop.unableToUpdateAylulPleaseTryAgain'))}finally{setBusy(false)}
  }
  return <div><p role="status">{state?.error?tr('desktop.aylulIsUnavailableYouCanRetry'):state?.visible?tr('desktop.aylulIsOnYourDesktop'):state?tr('desktop.aylulIsHidden'):tr('desktop.connectingToAylul')}</p>
    <div className="mt-3 grid gap-3">
      <label className="flex gap-2"><input type="checkbox" role="switch" checked={state?.visible??false} disabled={busy||state===null} onChange={event=>{void act(()=>setCompanionVisible(event.target.checked))}}/>{tr('desktop.showAylulOnTheDesktop')}</label>
      <label className="flex gap-2"><input type="checkbox" role="switch" checked={state!==null&&!state.paused} disabled={busy||state===null} onChange={event=>{void act(()=>setCompanionPaused(!event.target.checked))}}/>{tr('desktop.motion')}</label>
      {state?.error&&<button disabled={busy} onClick={()=>{void act(()=>setCompanionVisible(true))}}>{tr('desktop.retryAylul')}</button>}
    </div>
    {(error||state?.error)&&<p role="alert">{error||tr('desktop.aylulIsUnavailableAccountAndTrayControls')}</p>}
  </div>
}
