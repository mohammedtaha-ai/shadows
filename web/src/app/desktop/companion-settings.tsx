import { providerTitle } from '@/app/agents'
import { colorOf } from '@/app/agents'
import { ColorDot } from '@/app/agents'
import {useEffect,useState} from 'react'
import {useQuery} from '@tanstack/react-query'
import {agentsQuery,providersQuery,providerPresetsQuery} from '@/api/aylul-profiles'
import {noteCompanionSend} from '@/desktop'
import {retryConnection} from '@/desktop'
import {connectBinding,useCompanionBinding,selectCompanionAgent,setCompanionPreviews,type BindingView} from '@/desktop'
import {useMessages} from '@/i18n'
import {agentsMessages,type AgentsKey} from '@/app/agents'
import {ReadLine} from '@/app/read-line'
import {desktopMessages} from './messages'
export function CompanionSettings(){
  const t=useMessages(desktopMessages),ta=useMessages(agentsMessages)
  const colorName=(color:{id:string;label:string})=>{const key=`color_${color.id}`;return key in agentsMessages.en?ta(key as AgentsKey):color.label}
  const agents=useQuery(agentsQuery),providers=useQuery(providersQuery),presets=useQuery(providerPresetsQuery)
  const [binding,setBinding]=useState<BindingView|null>(null),[error,setError]=useState<string|null>(null),[busy,setBusy]=useState(false)
  const receive=(view:BindingView)=>setBinding(previous=>previous&&previous.revision>=view.revision?previous:view)
  useEffect(()=>connectBinding(receive,()=>setError(t('companionLoadFailed'))),[t])
  async function select(agent:string|null){
    setBusy(true);setError(null)
    try{receive(await selectCompanionAgent(agent))}
    catch{setError(t('agentSelectFailed'))}finally{setBusy(false)}
  }
  async function previews(enabled:boolean){
    setBusy(true);setError(null)
    try{receive(await setCompanionPreviews(enabled))}
    catch{setError(t('previewSaveFailed'))}finally{setBusy(false)}
  }
  return <div id="companion-settings" className="mt-4 grid gap-3">
    <label className="grid gap-1">{t('companionAgent')}
      <select aria-label={t('companionAgent')} disabled={busy||!binding||!agents.data||!providers.data}
        value={binding?.agent??''} onChange={event=>{void select(event.target.value||null)}} className="rounded border bg-background p-2">
        <option value="">{t('chooseAgent')}</option>
        {binding?.agent&&agents.data&&!agents.data.agents.some(agent=>agent.slug===binding.agent&&!agent.deleted)&&<option disabled value={binding.agent}>{t('selectedUnavailable')}</option>}
        {agents.data?.agents.filter(agent=>!agent.deleted).map(agent=><option key={agent.slug} value={agent.slug}>
          {agent.name} · {(() => { const provider=providers.data?.find(provider=>provider.slug===agent.provider); return provider?providerTitle(provider,presets.data??[]):agent.provider })()} · {agent.default_model}
        </option>)}
      </select>
    </label>
    {binding?.agent && agents.data?.agents.some(agent=>agent.slug===binding.agent&&!agent.deleted)&&<p className="flex items-center gap-2 text-sm"><ColorDot id={agents.data.agents.find(agent=>agent.slug===binding.agent)?.character_color}/>{t('characterColour')} {colorName(colorOf(agents.data.agents.find(agent=>agent.slug===binding.agent)?.character_color))}</p>}
    <button disabled={busy} onClick={()=>{void retryConnection().catch(()=>setError(t('retryCoreFailed')))}}>{t('retryCompanion')}</button>
    <p className="text-sm text-muted-foreground">{t('staysWithAgent')}</p>
    <label className="flex gap-2"><input type="checkbox" role="switch" checked={binding?.previews??true} disabled={busy||!binding}
      onChange={event=>{void previews(event.target.checked)}}/>{t('showPreview')}</label>
    {error&&!binding&&<button disabled={busy} onClick={()=>{void select(null)}}>{t('clearSelection')}</button>}
    {error&&<p role="alert">{error}</p>}
    <ReadLine read={[agents,providers]} unread={t('agentsLoadFailed')}/>
  </div>
}

export function UseWithCompanion({threadId,profile,harness}:{threadId:string;profile:string|null;harness:string}){
  const t=useMessages(desktopMessages)
  const binding=useCompanionBinding()
  const [busy,setBusy]=useState(false)
  if(harness!=='aylul'||!profile||binding?.agent!==profile)return null
  return <button disabled={busy} className="rounded border px-2 py-1 text-xs" onClick={()=>{
    setBusy(true);void noteCompanionSend(threadId).finally(()=>setBusy(false))
  }}>{t('useWithCompanion')}</button>
}
