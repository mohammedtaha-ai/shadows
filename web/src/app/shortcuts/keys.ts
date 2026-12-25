// One job: naming every key the app answers, for whoever shows one.

/** Each with the word for what it does in `messages.ts`. */
export const SHORTCUTS = {
  go: { next: 'Alt+N', today: 'Alt+Y', palette: 'Ctrl+K', settings: 'Ctrl+,' },
  view: { sidebar: 'Ctrl+B', panel: 'Ctrl+Alt+B', list: '?' },
  write: { send: 'Enter', line: 'Shift+Enter', commands: '/', photos: 'Ctrl+U' },
} as const

export type ShortcutGroup = keyof typeof SHORTCUTS
type NamesOf<G> = G extends ShortcutGroup ? keyof (typeof SHORTCUTS)[G] : never
export type ShortcutName = NamesOf<ShortcutGroup>

export const KEYS = { ...SHORTCUTS.go, ...SHORTCUTS.view, ...SHORTCUTS.write } as const satisfies Record<ShortcutName, string>
