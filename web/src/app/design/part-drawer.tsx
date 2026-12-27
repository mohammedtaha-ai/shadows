// One job: the part form in a drawer at the side of whatever shows the part.
import { Rich, tr } from '@/i18n'
import { useQuery } from '@tanstack/react-query'
import { partQuery } from '@/api/design'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { SkeletonContent } from '@/components/ui/skeleton'
import { ErrorLine } from '../error-line'
import { PartEditor, type Place } from './part-editor'

export function PartDrawer({ projectId, partId, inside, places, onClose }: {
  projectId: string
  /** The part to change; without one a new part is made under `inside`. */
  partId?: string
  inside: string | null
  places: Place[]
  onClose: () => void
}) {
  const part = useQuery({ ...partQuery(projectId, partId ?? ''), enabled: partId !== undefined })
  return (
    <Dialog open onOpenChange={open => { if (!open) onClose() }}>
      <DialogContent className="top-0 right-0 left-auto flex h-dvh max-w-full translate-x-0 translate-y-0 flex-col gap-3 rounded-none p-4 sm:max-w-lg">
        <DialogTitle>{partId === undefined ? tr('design.newPart') : <><Rich text="design.edit3" parts={{ bdi: <bdi>{part.data?.part.content.title}</bdi> }} /></>}</DialogTitle>
        <div className="min-h-0 flex-1 overflow-y-auto">
          {partId !== undefined && part.isPending && <SkeletonContent label={tr('design.loadingPart')} layout="form" />}
          {part.error && <ErrorLine error={part.error} />}
          {partId === undefined
            ? <PartEditor projectId={projectId} places={places} inside={inside} onCreated={onClose} />
            : part.data && <PartEditor key={partId} projectId={projectId} saved={part.data} places={places} inside={inside} />}
        </div>
      </DialogContent>
    </Dialog>
  )
}
