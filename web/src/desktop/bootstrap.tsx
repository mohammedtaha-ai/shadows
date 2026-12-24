import {createRoot} from 'react-dom/client'
import type {ReactNode} from 'react'
import {setDaemonOrigin} from '../api/daemon-origin'
import {connectionBridge,openExternal} from './native'
import {connectionProblem,waitForReady,type ConnectionView} from './runtime'

export async function prepareDesktop(connectionSettings:ReactNode):Promise<void>{
  const element=document.getElementById('root')
  if(!element)throw new Error('missing_root')
  const arabic = document.documentElement.lang === 'ar'
  const starting = arabic ? 'جارٍ تشغيل النواة المحلية…' : 'Starting local Core…'
  const configure = arabic ? 'يستخدم Shadows أدوات Claude Code وCodex الموجودة على جهازك. هذه هي البرامج التي وجدها.' : 'It plans and builds with the Claude Code and Codex already on this computer. These are the programs it found.'
  const root=createRoot(element)
  const render=(view:ConnectionView)=>root.render(<main className="mx-auto flex min-h-dvh max-w-xl flex-col justify-center gap-6 p-8">
    <header className="space-y-2">
      <img src="./favicon.svg" alt="" className="size-11"/>
      <h1 className="text-2xl font-semibold tracking-tight">{arabic ? (view.state==='starting'?'جارٍ تشغيل Shadows':view.state==='failed'?'تعذّر تشغيل Shadows':'مرحبًا بك في Shadows') : view.state==='starting'?'Starting Shadows':view.state==='failed'?'Shadows did not start':'Welcome to Shadows'}</h1>
      <p role="status" className="text-sm text-muted-foreground">{view.state==='starting'?starting:
        view.error?connectionProblem(view.error):configure}</p>
    </header>
    {view.state!=='starting'&&connectionSettings}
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
    if(view.configurationId!==configurationId){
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
