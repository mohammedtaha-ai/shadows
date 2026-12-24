import { FoundProgramsCard } from './found-programs'
import {useEffect,useState,type FormEvent} from 'react'
import {connectionBridge,connectionConfig,saveConnection,retryConnection,type LaunchConfig} from '@/desktop/startup'
import {connectionProblem} from '@/desktop/startup'
import type {ConnectionView} from '@/desktop/startup'
import {Button} from '@/components/ui/button'
const empty:LaunchConfig={configurationId:'',executable:'',db:'',node:'',adapter:'',harness:'',aylulConfig:'',origin:'http://127.0.0.1:4318'}
const fields=[
  ['executable','Shadows executable'],['db','Existing database'],['node','Node executable'],
  ['adapter','ACP adapter'],['harness','Claude Code executable'],['aylulConfig','AYLUL configuration'],
  ['origin','Local Core address'],
] as const
export function ConnectionSettings(){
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
  return <div className="grid max-w-xl gap-6"><FoundProgramsCard running={connection?.state==='ready'}/><form onSubmit={event=>{void save(event)}} className="grid max-w-xl gap-3" aria-label="Local Core settings">
    <h2 className="text-lg font-medium">Local Core</h2>
    <p className="text-sm text-muted-foreground">Shadows starts its local program by itself, and it stays running when you quit this window.</p>
    <p role="status">{connection?.state==='ready'?'Running':connection?.state==='starting'?'Starting…':'Not running'}</p>
    <p className="break-all text-sm">{connection?.origin??config.origin}</p>
    <details className="space-y-3">
      <summary className="cursor-pointer text-sm font-medium">Choose the paths yourself</summary>
      {fields.map(([key,label])=><label key={key} className="grid gap-1 text-sm">{label}<input required value={config[key]} onChange={event=>setConfig({...config,[key]:event.target.value})} className="rounded border bg-background px-3 py-2"/></label>)}
    </details>
    {error&&<p role="alert" className="text-sm text-destructive-foreground">{connectionProblem(error)}</p>}
    <div className="flex gap-3"><Button disabled={busy} type="submit" variant="outline">Save connection</Button>
      <Button disabled={busy} type="button" variant="ghost" onClick={()=>{void retryConnection().catch(()=>setError('core_unavailable'))}}>Retry</Button></div>
  </form></div>
}
