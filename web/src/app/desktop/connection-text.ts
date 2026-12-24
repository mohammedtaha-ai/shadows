// The English text of the Local Core form. It lives apart from the catalog because the
// bootstrap form may not import i18n, which reaches the HTTP client; the settings dialog
// passes the translated text in.

export const connectionText = {
  fieldExecutable: 'Shadows executable',
  fieldDb: 'Existing database',
  fieldNode: 'Node executable',
  fieldAdapter: 'ACP adapter',
  fieldHarness: 'Claude Code executable',
  fieldAylulConfig: 'AYLUL configuration',
  fieldOrigin: 'Local Core address',
  localCoreSettings: 'Local Core settings',
  localCore: 'Local Core',
  localCoreHint: 'Use your existing local files. Core starts automatically and remains running when you quit.',
  running: 'Running',
  starting: 'Starting…',
  notRunning: 'Not running',
  advanced: 'Advanced',
  saveConnection: 'Save connection',
  retry: 'Retry',
} as const

export type ConnectionKey = keyof typeof connectionText
export type ConnectionText = (key: ConnectionKey) => string
