import { DirectionProvider } from '@base-ui/react/direction-provider'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider } from '@tanstack/react-router'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { isRtl } from '@/i18n/language'
import { requestDefaults } from './api/error'
import {VersionGate} from './app/version-gate'
import { router } from './router'


/** The app's one QueryClient. */
const queryClient = new QueryClient({defaultOptions:requestDefaults})

export function mountApplication(root:HTMLElement):void {
createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <DirectionProvider direction={isRtl() ? 'rtl' : 'ltr'}><VersionGate><RouterProvider router={router} /></VersionGate></DirectionProvider>
    </QueryClientProvider>
  </StrictMode>,
)

}
