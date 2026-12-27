// One job: the start of the page once its language is loaded.
import {tr} from '@/i18n'
import {bootApplication,capabilities,loadNativeGate} from './desktop/startup'

const root=document.getElementById('root')
if(!root)throw new Error('index.html has no #root')
export const start=():Promise<void>=>bootApplication(capabilities.localCore,async ()=>{
  const desktop=await loadNativeGate()
  const {ConnectionSettings}=await import('./app/desktop/startup')
  await desktop.prepareDesktop(<ConnectionSettings welcome/>)
  desktop.externalLinks()
},async ()=>{
  const {mountApplication}=await import('./app-root')
  mountApplication(root)
  if(capabilities.tray){
    const {connectNavigation,groupNavigationRoute,nameTray}=await import('./desktop')
    // The menu works in English without it.
    void nameTray().catch(()=>{})
    const {router}=await import('./router')
    await connectNavigation(async (destination,panelRoute)=>{
      switch(destination.kind){
        case 'companionSettings':await router.navigate({to:'/settings',hash:'companion-settings'});return
        case 'agentDraft':await router.navigate({to:'/aylul/agents/$slug/new',params:{slug:destination.agent}});return
        case 'conversation':await router.navigate({to:'/projects/$projectId/threads/$threadId',params:{projectId:destination.projectId,threadId:destination.threadId}});return
        case 'group':await router.navigate(groupNavigationRoute(destination));return
        case 'agentSettings':
        case 'newAgent':
        case 'settings':if(!panelRoute)throw Error('navigation_invalid');await router.navigate(panelRoute);return
      }
    },async()=>{await router.load()})
  }
}).catch(()=>{root.textContent=tr('common.unableToStartAylulReloadToRetry')})
