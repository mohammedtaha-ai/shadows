// One job: a number of files in the page's language.

import { useMessages } from '@/i18n'
import { tasksMessages } from '../tasks-messages'

/** "1 file", "2 files", "5 files" in the chosen language. */
export function useFileCount(): (n: number) => string {
  const t = useMessages(tasksMessages)
  return (n) => t(n === 1 ? 'filesOne' : n === 2 ? 'filesTwo' : 'filesMany', { n })
}
