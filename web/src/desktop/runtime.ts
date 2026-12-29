import { tr } from '@/i18n'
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
  core_config_invalid:tr('desktop.theSavedSettingsCannotBeReadStart'),
  core_config_unavailable:tr('desktop.theSettingsFileCannotBeOpenedCheck'),
  core_path_invalid:tr('desktop.aProgramOrFileShadowsUsedIs'),
  core_programs_missing:tr('desktop.somethingShadowsNeedsIsMissing'),
  core_origin_invalid:tr('desktop.theAddressMustBeThisComputerSuch'),
  core_address_in_use:tr('desktop.anotherProgramIsAlreadyUsingShadowsAddress'),
  core_start_failed:tr('desktop.shadowsStoppedWhileItWasStartingRetry'),
  core_database_newer:tr('desktop.yourDataWasLastOpenedByA'),
  core_updated:tr('desktop.shadowsWasUpdatedRestartItToUse'),
  core_stop_failed:tr('desktop.theRunningShadowsCouldNotBeStopped'),
  core_start_timeout:tr('desktop.shadowsIsTakingLongerThanUsualRetry'),
  core_identity_mismatch:tr('desktop.aDifferentShadowsAnswersAtThisAddress'),
}
/** What a restart costs: the running Core is stopped with everything it does. */
export const restartCost=(working:number|null|undefined):string=>
  (working?`${tr('desktop.tasksBeingBuilt',{count:working})} `:'')+tr('desktop.agentsThatAreWorkingStopWhenIt')
/** What a native error code means to the person. */
export const connectionProblem=(code:string):string=>PROBLEMS[code]??tr('desktop.shadowsIsNotAnsweringRetry')
