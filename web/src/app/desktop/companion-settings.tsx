import { tr } from '@/i18n'
import { providerTitle } from '@/app/agents'
import { colorOf } from '@/app/agents'
import { ColorDot } from '@/app/agents'
import {useEffect,useState} from 'react'
import {useQuery} from '@tanstack/react-query'
import {agentsQuery,providersQuery,providerPresetsQuery} from '@/api/aylul-profiles'
import {noteCompanionSend} from '@/desktop'
import {retryConnection} from '@/desktop'
import {connectBinding,useCompanionBinding,selectCompanionAgent,setCompanionPreviews,type BindingView} from '@/desktop'
export function CompanionSettings(){
  const agents=useQuery(agentsQuery),providers=useQuery(providersQuery),presets=useQuery(providerPresetsQuery)
  const [binding,setBinding]=useState<BindingView|null>(null),[error,setError]=useState<string|null>(null),[busy,setBusy]=useState(false)
  const receive=(view:BindingView)=>setBinding(previous=>previous&&previous.revision>=view.revision?previous:view)
  useEffect(()=>connectBinding(receive,()=>setError(tr('desktop.unableToLoadCompanionSettingsPleaseRetry'))),[])
  async function select(agent:string|null){
    setBusy(true);setError(null)
    try{receive(await selectCompanionAgent(agent))}
    catch{setError(tr('desktop.unableToSelectThisAgentPleaseRetry'))}finally{setBusy(false)}
  }
  async function previews(enabled:boolean){
    setBusy(true);setError(null)
    try{receive(await setCompanionPreviews(enabled))}
    catch{setError(tr('desktop.unableToSaveReplyPreviewsPleaseRetry'))}finally{setBusy(false)}
  }
  return <div id="companion-settings" className="mt-4 grid gap-3">
    <label className="grid gap-1">{tr('desktop.companionAgent')}
      <select aria-label={tr('desktop.companionAgent')} disabled={busy||!binding||!agents.data||!providers.data}
        value={binding?.agent??''} onChange={event=>{void select(event.target.value||null)}} className="rounded border bg-background p-2">
        <option value="">{tr('desktop.chooseAnAgent')}</option>
        {binding?.agent&&agents.data&&!agents.data.agents.some(agent=>agent.slug===binding.agent&&!agent.deleted)&&<option disabled value={binding.agent}>{tr('desktop.selectedAgentUnavailable')}</option>}
        {agents.data?.agents.filter(agent=>!agent.deleted).map(agent=><option key={agent.slug} value={agent.slug}>
          {agent.name} · {(() => { const provider=providers.data?.find(provider=>provider.slug===agent.provider); return provider?providerTitle(provider,presets.data??[]):agent.provider })()} · {agent.default_model}
        </option>)}
      </select>
    </label>
    {binding?.agent && agents.data?.agents.some(agent=>agent.slug===binding.agent&&!agent.deleted)&&<p className="flex items-center gap-2 text-sm"><ColorDot id={agents.data.agents.find(agent=>agent.slug===binding.agent)?.character_color}/>{tr('desktop.characterColour', { character_color: colorOf(agents.data.agents.find(agent=>agent.slug===binding.agent)?.character_color).label })}</p>}
    <button disabled={busy} onClick={()=>{void retryConnection().catch(()=>setError(tr('desktop.unableToRetryLocalCore')))}}>{tr('desktop.retryCompanionConnection')}</button>
    <p className="text-sm text-muted-foreground">{tr('desktop.thisCharacterStaysWithTheSelectedAgent')}</p>
    <label className="flex gap-2"><input type="checkbox" role="switch" checked={binding?.previews??true} disabled={busy||!binding}
      onChange={event=>{void previews(event.target.checked)}}/>{tr('desktop.showAShortReplyPreview')}</label>
    {error&&!binding&&<button disabled={busy} onClick={()=>{void select(null)}}>{tr('desktop.clearCompanionSelection')}</button>}
    {(error||agents.error||providers.error)&&<p role="alert">{error??tr('desktop.unableToLoadAgentsCharacterVisibilityAnd')}</p>}
  </div>
}

export function UseWithCompanion({threadId,profile,harness}:{threadId:string;profile:string|null;harness:string}){
  const binding=useCompanionBinding()
  const [busy,setBusy]=useState(false)
  if(harness!=='aylul'||!profile||binding?.agent!==profile)return null
  return <button disabled={busy} className="rounded border px-2 py-1 text-xs" onClick={()=>{
    setBusy(true);void noteCompanionSend(threadId).finally(()=>setBusy(false))
  }}>{tr('desktop.useWithCompanion')}</button>
}
