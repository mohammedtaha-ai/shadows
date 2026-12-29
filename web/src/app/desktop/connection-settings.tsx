import { tr } from '@/i18n'
import { FoundProgramsCard } from './found-programs'
import {useEffect,useState,type FormEvent} from 'react'
import {connectionBridge,connectionConfig,saveConnection,retryConnection,type LaunchConfig} from '@/desktop/startup'
import {connectionProblem} from '@/desktop/startup'
import type {ConnectionView} from '@/desktop/startup'
import {Input} from '@/components/ui/input'
import {Button} from '@/components/ui/button'
const empty:LaunchConfig={configurationId:'',executable:'',db:'',node:'',adapter:'',harness:'',aylulConfig:'',origin:'http://127.0.0.1:4318'}
const fields=[
  ['executable',tr('desktop.shadowsExecutable')],['db',tr('desktop.existingDatabase')],['node',tr('desktop.nodeExecutable')],
  ['adapter',tr('desktop.acpAdapter')],['harness',tr('desktop.claudeCodeExecutable')],['aylulConfig',tr('desktop.aylulConfiguration')],
  ['origin',tr('desktop.localCoreAddress')],
] as const
/** `welcome`: before Core runs, under a heading that already says where it stands. */
export function ConnectionSettings({welcome=false}:{welcome?:boolean}){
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
  const advanced=<details className="space-y-3">
    <summary className="cursor-pointer text-sm text-muted-foreground">{tr('desktop.chooseThePathsYourself')}</summary>
    <div className="mt-3 grid gap-3">
      {fields.map(([key,label])=><label key={key} className="grid gap-1 text-sm">{label}<Input required dir="ltr" value={config[key]} onChange={event=>setConfig({...config,[key]:event.target.value})} className="font-mono text-xs"/></label>)}
      <div><Button disabled={busy} type="submit" variant="outline">{tr('desktop.saveConnection')}</Button></div>
    </div>
  </details>
  const retry=<Button disabled={busy} type="button" variant="ghost" onClick={()=>{void retryConnection().catch(()=>setError('core_unavailable'))}}>{tr('desktop.retry')}</Button>
  return <div className="grid max-w-xl gap-6">
    {!welcome&&<div className="flex items-start gap-4">
      <div className="min-w-0 flex-1 space-y-1">
        <h2 className="text-lg font-medium">{tr('desktop.localCore')}</h2>
        <p className="text-sm text-muted-foreground">{tr('desktop.shadowsStartsItsLocalProgramByItself')}</p>
        <p className="text-sm"><span role="status">{connection?.state==='ready'?tr('desktop.running'):connection?.state==='starting'?tr('desktop.starting'):tr('desktop.notRunning')}</span>
          <span dir="ltr" className="ms-2 break-all text-muted-foreground">{connection?.origin??config.origin}</span></p>
      </div>
      {retry}
    </div>}
    <FoundProgramsCard running={connection?.state==='ready'}/>
    <form onSubmit={event=>{void save(event)}} aria-label={tr('desktop.localCoreSettings')} className="grid gap-3">
      {advanced}
      {error&&<p role="alert" className="text-sm text-destructive-foreground">{connectionProblem(error)}</p>}
      {welcome&&connection?.state==='failed'&&<div>{retry}</div>}
    </form>
  </div>
}
