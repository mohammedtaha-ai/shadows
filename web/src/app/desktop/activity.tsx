import { tr } from '@/i18n'
import {aylulMessage,capabilities} from '@/desktop'
import {Alert,AlertDescription,AlertTitle} from '@/components/ui/alert'
import {SessionsPanel} from './sessions-panel'
import {ApprovalsPanel} from './approvals-panel'
import {useActivity} from './use-activity'
export function Activity(){
  return capabilities.localCore ? <LocalActivity/> : (
    <div className="flex flex-1 items-center justify-center p-8">
      <p className="surface-panel rounded-2xl px-6 py-4 text-sm text-muted-foreground">
        {tr('desktop.localActivityIsAvailableInTheDesktop')}
      </p>
    </div>
  )
}
function LocalActivity(){
  const {state,failure,refresh}=useActivity()
  return (
    <div className="flex-1 overflow-y-auto">
     <div className="mx-auto max-w-4xl space-y-8 px-4 py-8 sm:px-8">
      <h1 className="text-lg font-semibold tracking-tight text-foreground">{tr('desktop.localActivity')}</h1>
      {state!==null&&failure!==null&&<Alert>
        <AlertTitle>{aylulMessage(failure)}</AlertTitle>
        <AlertDescription>{tr('desktop.thisIsTheLastAnswer')}</AlertDescription>
      </Alert>}
      {/* A request holds Claude until it is answered, so it stands above however many sessions there are. */}
      <ApprovalsPanel state={state} refresh={refresh}/>
      <SessionsPanel state={state} failure={failure} refresh={refresh}/>
     </div>
    </div>
  )
}
