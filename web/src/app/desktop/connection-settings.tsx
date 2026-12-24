import {useEffect,useState,type FormEvent} from 'react'
import {connectionBridge,connectionConfig,saveConnection,retryConnection,type LaunchConfig} from '@/desktop/startup'
import type {ConnectionView} from '@/desktop/startup'
import {connectionText,type ConnectionKey,type ConnectionText} from './connection-text'
const empty:LaunchConfig={configurationId:'',executable:'',db:'',node:'',adapter:'',harness:'',aylulConfig:'',origin:'http://127.0.0.1:4318'}
const fields:readonly (readonly [keyof LaunchConfig, ConnectionKey])[]=[
  ['executable','fieldExecutable'],['db','fieldDb'],['node','fieldNode'],
  ['adapter','fieldAdapter'],['harness','fieldHarness'],['aylulConfig','fieldAylulConfig'],
  ['origin','fieldOrigin'],
]
const english:ConnectionText=key=>connectionText[key]
/** `text` is the settings dialog's translation; the bootstrap form renders English without it. */
export function ConnectionSettings({text:t=english}:{text?:ConnectionText}={}){
  const [config,setConfig]=useState(empty),[error,setError]=useState<string|null>(null),[busy,setBusy]=useState(false)
  const [connection,setConnection]=useState<ConnectionView|null>(null)
  useEffect(()=>{
    let active=true,revision=-1,off:(()=>void)|undefined
    const receive=(view:ConnectionView)=>{
      if(active&&view.revision>revision){revision=view.revision;setConnection(view)}
    }
    void connectionConfig().then(value=>{if(active&&value)setConfig(value)}).catch(()=>{if(active)setError('core_config_unavailable')})
    void connectionBridge.listen(receive).then(dispose=>{
      if(!active){dispose();return}off=dispose
      return connectionBridge.snapshot().then(receive)
    }).catch(()=>{if(active)setError('core_unavailable')})
    return ()=>{active=false;off?.()}
  },[])
  async function save(event:FormEvent){
    event.preventDefault();setBusy(true);setError(null)
    try{await saveConnection(config)}catch(reason){setError(typeof reason==='string'?reason:'core_config_invalid')}finally{setBusy(false)}
  }
  return <form onSubmit={event=>{void save(event)}} className="grid max-w-xl gap-3" aria-label={t('localCoreSettings')}>
    <h2 className="text-lg font-medium">{t('localCore')}</h2>
    <p className="text-sm text-muted-foreground">{t('localCoreHint')}</p>
    <p role="status">{connection?.state==='ready'?t('running'):connection?.state==='starting'?t('starting'):t('notRunning')}</p>
    <p className="break-all text-sm" dir="ltr">{connection?.origin??config.origin}</p>
    <details className="space-y-3">
      <summary className="cursor-pointer text-sm font-medium">{t('advanced')}</summary>
      {fields.map(([key,label])=><label key={key} className="grid gap-1 text-sm">{t(label)}<input required dir="ltr" value={config[key]} onChange={event=>setConfig({...config,[key]:event.target.value})} className="rounded border bg-background px-3 py-2"/></label>)}
    </details>
    {error&&<p role="alert"><bdi dir="ltr">{error}</bdi></p>}
    <div className="flex gap-3"><button disabled={busy} type="submit" className="rounded border px-3 py-2">{t('saveConnection')}</button>
      <button disabled={busy} type="button" onClick={()=>{void retryConnection().catch(()=>setError('core_unavailable'))}} className="rounded border px-3 py-2">{t('retry')}</button></div>
  </form>
}
