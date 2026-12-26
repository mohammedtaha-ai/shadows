export interface ConnectionView {
  revision:number
  state:'unconfigured'|'starting'|'ready'|'failed'
  configurationId:string|null
  origin:string|null
  error:string|null
  /** Core's own last words, when it failed to start. */
  detail?:string|null
  /** The tasks an older Core is building, when it waits for a restart. */
  working?:number|null
}
interface ConnectionBridge {
  listen(callback:(view:ConnectionView)=>void):Promise<()=>void>
  snapshot():Promise<ConnectionView>
}
export function isDesktop():boolean {
  return typeof window!=='undefined' && '__TAURI_INTERNALS__' in window
}
export async function bootApplication(
  desktop:boolean,prepare:()=>Promise<void>,mount:()=>Promise<void>,
):Promise<void> {
  if(desktop) await prepare()
  await mount()
}
export async function waitForReady(
  bridge:ConnectionBridge,onState:(view:ConnectionView)=>void,
):Promise<ConnectionView> {
  return new Promise((resolve,reject)=>{
    let revision=-1,disposed=false,off:(()=>void)|undefined
    const accept=(view:ConnectionView)=>{
      if(disposed || view.revision<=revision)return
      revision=view.revision
      onState(view)
      if(view.state==='ready' && view.origin!==null){
        disposed=true
        off?.()
        resolve(view)
      }
    }
    void bridge.listen(accept).then(dispose=>{
      if(disposed){dispose();return}
      off=dispose
      return bridge.snapshot().then(accept)
    }).catch(error=>{disposed=true;off?.();reject(error)})
  })
}
const PROBLEMS:Record<string,string>={
  core_config_invalid:'The saved settings cannot be read. Start with the programs found below.',
  core_config_unavailable:'The settings file cannot be opened. Check that the disk is not full or read-only.',
  core_path_invalid:'A program or file Shadows used is gone. Start with the programs found below.',
  core_programs_missing:'Something Shadows needs is missing.',
  core_origin_invalid:'The address must be this computer, such as http://127.0.0.1:4318.',
  core_address_in_use:'Another program is already using Shadows\u2019 address. If it is a `shadows serve` you started, stop it and retry.',
  core_start_failed:'Shadows stopped while it was starting. Retry; if it stops again, look at the programs below.',
  core_database_newer:'Your data was last opened by a newer version of Shadows, and this version cannot read it. Start or build the newer version; your data is untouched.',
  core_updated:'Shadows was updated. Restart it to use the new version.',
  core_stop_failed:'The running Shadows could not be stopped. End \u201cshadows\u201d in Task Manager, then retry.',
  core_start_timeout:'Shadows is taking longer than usual. Retry in a moment.',
  core_identity_mismatch:'A different Shadows answers at this address. Stop it and retry.',
}
/** What a restart costs: the running Core is stopped with everything it does. */
export const restartCost=(working:number|null|undefined):string=>
  (working?`${working===1?'1 task is':`${working} tasks are`} being built right now. `:'')+'Agents that are working stop when it restarts; what they did so far is kept.'
/** What a native error code means to the person. */
export const connectionProblem=(code:string):string=>PROBLEMS[code]??'Shadows is not answering. Retry.'
