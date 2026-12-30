// One job: the round number a mark carries, as the page's layer draws it.

export function MarkNumber({ id }: { id: number }) {
  return <span className="grid size-5 place-items-center rounded-full rounded-ee-xs bg-accent-line text-[0.7rem] font-semibold text-primary-foreground tabular-nums">{id}</span>
}
