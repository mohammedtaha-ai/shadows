import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider } from '@tanstack/react-router'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { requestDefaults } from './api/error'
import {VersionGate} from './app/version-gate'
import { I18nProvider } from './i18n'
import { router } from './router'


/** The app's one QueryClient. */
const queryClient = new QueryClient({defaultOptions:requestDefaults})

export function mountApplication(root:HTMLElement):void {
createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <I18nProvider>
        <VersionGate><RouterProvider router={router} /></VersionGate>
      </I18nProvider>
    </QueryClientProvider>
  </StrictMode>,
)

}
