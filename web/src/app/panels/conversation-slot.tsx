// One job: the panels only the open conversation can fill. The shell holds the tab and an empty place;
// the conversation, which holds the live stream, draws into it.
import type { ReactNode } from 'react'
import { useCallback } from 'react'
import { createPortal } from 'react-dom'
import { usePanels } from './panels-context'

function Slot({ id }: { id: string }) {
  const { setSlot } = usePanels()
  const hold = useCallback((element: HTMLElement | null) => setSlot(id, element), [id, setSlot])
  return <div ref={hold} className="flex min-h-0 flex-1 flex-col empty:hidden" />
}
export const DetailsSlot = () => <Slot id="details" />
export const SubagentSlot = () => <Slot id="subagent" />
export const RecordSlot = () => <Slot id="record" />
/** The part of Changes that is this conversation's own edits. */
export const EditsSlot = () => <Slot id="changes" />

/** Draws `children` in the panel of this id while its tab shows, and nowhere otherwise. */
export function PanelContent({ id, children }: { id: string; children: ReactNode }) {
  const slot = usePanels().slots[id]
  return slot == null ? null : createPortal(children, slot)
}
