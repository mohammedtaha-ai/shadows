import { RequestWait } from './request-wait'
import { SkeletonContent } from '@/components/ui/skeleton'

export function PagePending() {
  return (
    <><SkeletonContent layout="detail" className="flex-1 p-6 md:p-8" />
    <RequestWait pending requestKey="page" /></>
  )
}
