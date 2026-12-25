// One job: the address that opens a file at its line in the person's own editor.
//
// Each editor registers its own address scheme with the system. A link of that scheme is all this gives:
// Shadows starts no program, and cannot tell whether the editor is on this machine.

import { useSyncExternalStore } from 'react'

const at = (scheme: string) => (file: string, line: number) => `${scheme}://file${file}:${line}`
const jetBrains = (scheme: string) => (file: string, line: number) => `${scheme}://open?file=${file.replace(/^\/(?=[A-Za-z]:)/, '')}&line=${line}`

export const EDITORS = [
  { id: 'vscode', name: 'VS Code', link: at('vscode') },
  { id: 'cursor', name: 'Cursor', link: at('cursor') },
  { id: 'windsurf', name: 'Windsurf', link: at('windsurf') },
  { id: 'zed', name: 'Zed', link: at('zed') },
  { id: 'idea', name: 'IntelliJ IDEA', link: jetBrains('idea') },
  { id: 'phpstorm', name: 'PhpStorm', link: jetBrains('phpstorm') },
] as const
type EditorId = (typeof EDITORS)[number]['id']

/** The whole path as an address holds it: '/' between parts, every other sign of a name escaped. */
function addressPath(directory: string, path: string): string {
  const whole = `${directory.replaceAll('\\', '/').replace(/\/+$/, '')}/${path}`
  const parts = whole.split('/').map((part, index) => index === 0 && /^[A-Za-z]:$/.test(part) ? part : encodeURIComponent(part))
  return `${whole.startsWith('/') ? '' : '/'}${parts.join('/')}`
}

export function editorLink(id: EditorId, directory: string, path: string, line: number): string {
  return EDITORS.find(editor => editor.id === id)!.link(addressPath(directory, path), line)
}

const KEY = 'shadows.editor'
const listeners = new Set<() => void>()
let chosen: EditorId | null | undefined

function read(): EditorId | null {
  if (chosen === undefined) {
    let saved: string | null = null
    try { saved = localStorage.getItem(KEY) } catch { /* Then it is asked again. */ }
    chosen = EDITORS.find(editor => editor.id === saved)?.id ?? null
  }
  return chosen
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}

/** The editor the person opens files in on this device; null until they choose. */
export const useChosenEditor = (): EditorId | null => useSyncExternalStore(subscribe, read)

export function chooseEditor(id: EditorId): void {
  chosen = id
  try { localStorage.setItem(KEY, id) } catch { /* It lasts until the reload. */ }
  listeners.forEach(listener => listener())
}
