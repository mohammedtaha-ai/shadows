// One job: a link in a reply to one of the app's own pages, opened in the app.

import { useRouter } from '@tanstack/react-router'
import type { ReactNode } from 'react'

export function ReplyLink({ href = '', children }: { href?: string; children?: ReactNode }) {
  const { history } = useRouter()
  return (
    <a href={history.createHref(href)} className="font-medium text-primary underline [overflow-wrap:anywhere]"
      onClick={event => {
        if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
        event.preventDefault()
        history.push(href)
      }}>
      {children}
    </a>
  )
}
