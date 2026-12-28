import { tr } from '@/i18n'
import {createRoot} from 'react-dom/client'
import type {ReactNode} from 'react'
import {setDaemonOrigin} from '../api/daemon-origin'
import {Button} from '../components/ui/button'
import {connectionBridge,openExternal,restartConnection} from './native'
import {connectionProblem,restartCost,waitForReady,type ConnectionView} from './runtime'

/** The running Core is older than the program on disk: nothing else is wrong. */
const updated=(view:ConnectionView)=>view.error==='core_updated'

export async function prepareDesktop(connectionSettings:ReactNode):Promise<void>{
  const element=document.getElementById('root')
  if(!element)throw new Error('missing_root')
  const root=createRoot(element)
  const render=(view:ConnectionView)=>root.render(<main className="mx-auto flex min-h-dvh max-w-xl flex-col justify-center gap-6 p-8">
    <header className="space-y-2">
      <img src="./favicon.svg" alt="" className="size-11"/>
      <h1 className="text-2xl font-semibold tracking-tight">{view.state==='starting'?tr('desktop.startingShadows'):updated(view)?tr('desktop.aNewVersionIsReady'):view.state==='failed'?tr('desktop.shadowsDidNotStart'):tr('desktop.welcomeToShadows')}</h1>
      <p role="status" className="text-sm text-muted-foreground">{view.state==='starting'?tr('desktop.oneMomentItsLocalProgramIsStarting'):
        view.error?connectionProblem(view.error):tr('desktop.itPlansAndBuildsWithTheClaude')}</p>
      {view.detail&&<p dir="ltr" className="break-words font-mono text-xs text-muted-foreground">{view.detail}</p>}
      {updated(view)&&<p className="text-sm text-muted-foreground">{restartCost(view.working)}</p>}
    </header>
    {updated(view)?<div><Button type="button" onClick={()=>{void restartConnection().catch(()=>{})}}>{tr('desktop.restartShadows')}</Button></div>
      :view.state!=='starting'&&connectionSettings}
  </main>)
  try{
    const ready=await waitForReady(connectionBridge,render)
    if(!ready.origin)throw new Error('core_unavailable')
    setDaemonOrigin(ready.origin)
    await watchConnection(ready.configurationId)
  }finally{root.unmount()}
}
export async function watchConnection(configurationId:string|null):Promise<()=>void>{
  let revision=-1
  const accept=(view:ConnectionView)=>{
    if(view.revision<=revision)return
    revision=view.revision
    // An updated Core is restarted from the start page, which a new load of this one shows.
    if(view.configurationId!==configurationId||updated(view)){
      window.location.hash='/?settings=core';window.location.reload()
    }
  }
  const off=await connectionBridge.listen(accept)
  try{accept(await connectionBridge.snapshot())}catch(error){off();throw error}
  return off
}
export function externalLinks():void{
  document.addEventListener('click',event=>{
    const target=event.target instanceof Element?event.target.closest('a'):null
    if(!target?.href)return
    const url=new URL(target.href)
    if(['http:','https:'].includes(url.protocol)&&url.origin!==location.origin){
      event.preventDefault()
      void openExternal(url.href).catch(()=>{})
    }
  })
}
