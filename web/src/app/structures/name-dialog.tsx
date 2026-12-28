// One job: ask the name of a new or copied structure.
import { tr } from '@/i18n'
import { useState, type FormEvent } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { ErrorLine } from '../error-line'

export function NameDialog({ open, onClose, title, about, initial, action, busy, error, onSubmit }: {
  open: boolean; onClose: () => void; title: string; about: string; initial: { name: string; about: string }
  action: string; busy: boolean; error: unknown; onSubmit: (value: { name: string; about: string }) => void
}) {
  return <Dialog open={open} onOpenChange={next => { if (!next) onClose() }}>
    <DialogContent>
      <Form title={title} about={about} initial={initial} action={action} busy={busy} error={error} onSubmit={onSubmit} />
    </DialogContent>
  </Dialog>
}

function Form({ title, about, initial, action, busy, error, onSubmit }: Omit<Parameters<typeof NameDialog>[0], 'open' | 'onClose'>) {
  const [name, setName] = useState(initial.name)
  const [text, setText] = useState(initial.about)
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (name.trim() !== '') onSubmit({ name: name.trim(), about: text.trim() })
  }
  return <form onSubmit={submit} className="grid gap-4">
    <DialogHeader><DialogTitle>{title}</DialogTitle><DialogDescription>{about}</DialogDescription></DialogHeader>
    <label className="grid gap-1.5 text-xs font-medium text-muted-foreground">{tr('structures.name')}
      <Input autoFocus dir="auto" value={name} onChange={event => setName(event.target.value)} /></label>
    <label className="grid gap-1.5 text-xs font-medium text-muted-foreground">{tr('structures.whatItIsFor')}
      <Input dir="auto" value={text} onChange={event => setText(event.target.value)} /></label>
    {error !== null && <ErrorLine error={error as Error} />}
    <DialogFooter>
      <DialogClose render={<Button type="button" variant="outline" />}>{tr('structures.cancel')}</DialogClose>
      <Button type="submit" disabled={busy || name.trim() === ''}>{action}</Button>
    </DialogFooter>
  </form>
}
