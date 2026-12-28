// One job: which form the project is shown in, and the one the person last chose.
export type Form = '3d' | '2d' | 'list'

const KEY = 'shadows.galaxy.form'
const FORMS: Form[] = ['3d', '2d', 'list']

export function storedForm(): Form | undefined {
  try {
    const saved = localStorage.getItem(KEY)
    return FORMS.find(form => form === saved)
  } catch {
    return undefined
  }
}

export function storeForm(form: Form) {
  try {
    localStorage.setItem(KEY, form)
  } catch {
    // Without storage the address still says which form is shown.
  }
}

/** The address first, then the last choice; a browser without WebGL never gets the 3D form. */
export function formFor(asked: Form | undefined, webgl: boolean): Form {
  const form = asked ?? storedForm() ?? (webgl ? '3d' : '2d')
  return form === '3d' && !webgl ? '2d' : form
}
