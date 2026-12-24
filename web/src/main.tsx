import './index.css'
import {bootApplication,capabilities,loadNativeGate} from './desktop/startup'

const root=document.getElementById('root')
if(!root)throw new Error('index.html has no #root')
void bootApplication(capabilities.localCore,async ()=>{
  const desktop=await loadNativeGate()
  const {ConnectionSettings, arabicConnectionText}=await import('./app/desktop/startup')
  let arabic = false
  try { arabic = localStorage.getItem('shadows.startupLanguage') === 'ar' } catch { /* English until the profile loads. */ }
  document.documentElement.lang = arabic ? 'ar' : 'en'
  document.documentElement.dir = arabic ? 'rtl' : 'ltr'
  await desktop.prepareDesktop(<ConnectionSettings welcome text={arabic ? key => arabicConnectionText[key] : undefined}/>)
  desktop.externalLinks()
},async ()=>{
  const {mountApplication}=await import('./app-root')
  mountApplication(root)
  if(capabilities.tray){
    const {connectNavigation,groupNavigationRoute}=await import('./desktop')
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
}).catch(()=>{root.textContent=document.documentElement.lang === 'ar' ? 'تعذّر بدء أيلول. أعد التحميل للمحاولة مجددًا.' : 'Unable to start AYLUL. Reload to retry.'})
