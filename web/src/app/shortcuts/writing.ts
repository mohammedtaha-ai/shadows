// One job: telling whether the keyboard belongs to something a person writes in or answers.

const PLAIN_INPUTS = new Set(['button', 'checkbox', 'color', 'file', 'image', 'radio', 'range', 'reset', 'submit'])

function field(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof HTMLElement)) return null
  if (target instanceof HTMLInputElement) return PLAIN_INPUTS.has(target.type) ? null : target
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return target
  return target.isContentEditable ? target : target.closest<HTMLElement>('[contenteditable="true"], [role="textbox"]')
}

export type Writing =
  | 'no'
  /** In a message box with nothing in it: the keyboard returns there after each answer. */
  | 'empty'
  | 'yes'

export function writing(target: EventTarget | null): Writing {
  const at = field(target)
  if (at === null) return 'no'
  return at instanceof HTMLTextAreaElement && at.value === '' && at.closest('[data-composer-input]') !== null ? 'empty' : 'yes'
}

/** A dialog or an open menu has the keyboard. */
export const taken = (): boolean => document.querySelector('[role="dialog"], [role="alertdialog"], [role="menu"]') !== null
