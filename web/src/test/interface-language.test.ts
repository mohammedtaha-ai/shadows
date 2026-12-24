import ts from 'typescript'
import { expect, it } from 'vitest'

const files = import.meta.glob<string>(
  ['../app/**/*.{ts,tsx}', '../components/**/*.{ts,tsx}', '!**/*.test.*', '!**/*.fixtures.*'],
  { query: '?raw', import: 'default', eager: true },
)
const exceptions = new Set<string>([
  'app/agents/agent-env.tsx | NAME', // Protocol or configuration example
  'app/agents/agent-settings.tsx | AYLUL', // Product name
  'app/agents/provider-form.tsx | MiniMax', // Product name
  'app/agents/provider-form.tsx | https://api.example.com/anthropic', // Protocol or configuration example
  'app/agreements/agreement-editor.tsx | · T', // Stable reference identifier
  'app/agreements/agreement-editor.tsx | · v', // Stable reference identifier
  'app/agreements/agreements-page.tsx | v', // Stable reference identifier
  'app/agreements/agreements-page.tsx | · v', // Stable reference identifier
  'app/agreements/binding-editor.tsx | v', // Stable reference identifier
  'app/agreements/binding-editor.tsx | · v', // Stable reference identifier
  'app/check-row.tsx | T', // Stable reference identifier
  'app/command-palette/command-palette.tsx | AYLUL', // Product name
  'app/command-palette/command-palette.tsx | Esc', // Shortcut
  'app/conversation/design-session-card.tsx | · r', // Stable reference identifier
  'app/conversation/design-target-suggestion.tsx | · r', // Stable reference identifier
  'app/conversation/design-targets.tsx | · r', // Stable reference identifier
  'app/conversation/focus-chip.tsx | T', // Stable reference identifier
  'app/conversation/recheck-notice.tsx | T', // Stable reference identifier
  'app/daemon-status.tsx | --allow-origin', // Command syntax
  'app/daemon-status.tsx | shadows serve', // Command syntax
  'app/desktop/found-programs.tsx | CODEX_HOME', // Environment variable
  'app/desktop/found-programs.tsx | codex login', // CLI command
  'app/settings/sections/voice.tsx | uv run scripts/local-voice.py', // CLI command
  'app/voice/dictation-parts.tsx | uv run scripts/local-voice.py', // CLI command
  'app/settings/sections/voice.tsx | English', // Language autonym
  'app/design-handoff.tsx | T', // Stable reference identifier
  'app/design-handoff.tsx | · v', // Stable reference identifier
  'app/design/identity-board.tsx | Cancel', // Sample of the project's own look, shown in both scripts
  'app/design/identity-board.tsx | Aa', // Sample of the project's own look, shown in both scripts
  'app/design/identity-board.tsx | Where is the problem?', // Sample of the project's own look, shown in both scripts
  'app/design/identity-board.tsx | Send report', // Sample of the project's own look, shown in both scripts
  'app/design/part-editor.tsx | · T', // Stable reference identifier
  'app/design/parts-view.tsx | T', // Stable reference identifier
  'app/design/roadmap-view.tsx | T', // Stable reference identifier
  'app/environment/environment-settings.tsx | .shadows/environment.json', // Protocol or configuration example
  'app/environment/environment-settings.tsx | NAME', // Protocol or configuration example
  'app/environment/environment-settings.tsx | npm run dev', // Command syntax
  'app/environment/secrets.tsx | STRIPE_SECRET_KEY', // Protocol or configuration example
  'app/extensions/mcp-form.tsx | HTTP', // Protocol or configuration example
  'app/extensions/mcp-form.tsx | stdio', // Protocol or configuration example
  'app/mockup-browser.tsx | v', // Stable reference identifier
  'app/panels/changes-panel.tsx | · v', // Stable reference identifier
  'app/panels/executors-panel.tsx | · v', // Stable reference identifier
  'app/project-settings/designer-settings.tsx | · v', // Stable reference identifier
  'app/project-state/element-panel.tsx | T', // Stable reference identifier
  'app/project-state/element-panel.tsx | r', // Stable reference identifier
  'app/project-state/element-panel.tsx | · r', // Stable reference identifier
  'app/project-state/element-panel.tsx | · v', // Stable reference identifier
  'app/project-state/state-view.tsx | T', // Stable reference identifier
  'app/settings/sections/code.tsx | .ts, .tsx', // Protocol or configuration example
  'app/settings/sections/external-agents.tsx | Authorization', // Protocol or configuration example
  'app/settings/sections/external-agents.tsx | Bearer &lt;token&gt;', // Protocol or configuration example
  'app/settings/sections/external-agents.tsx | Claude Code', // Product name
  'app/settings/sections/external-agents.tsx | Codex', // Product name
  'app/settings/sections/external-agents.tsx | SHADOWS_TOKEN', // Protocol or configuration example
  'app/settings/sections/external-agents.tsx | Windows', // Product name
  'app/settings/sections/external-agents.tsx | shadows', // Protocol or configuration example
  'app/shell/top-bar.tsx | Ctrl+Alt+B', // Shortcut
  'app/sidebar/account-menu.tsx | Ctrl+,', // Shortcut
  'app/sidebar/nav-rows.tsx | Ctrl+K', // Shortcut
  'app/sidebar/sidebar-toggle.tsx | (Ctrl+B)', // Shortcut
  'app/tasks/attempt-files.tsx | :./&lt;path&gt;', // Command syntax
  'app/tasks/attempt-files.tsx | git show refs/shadows/saved/', // Command syntax
  'app/tasks/brief-panel.tsx | T', // Stable reference identifier
  'app/tasks/brief-panel.tsx | r', // Stable reference identifier
  'app/tasks/brief-panel.tsx | v', // Stable reference identifier
  'app/tasks/task-header.tsx | T', // Stable reference identifier
  'app/workflows/inspect-panel.tsx | T', // Stable reference identifier
  'app/workflows/linked-node.tsx | · T', // Stable reference identifier
  'app/workflows/phase-node.tsx | T', // Stable reference identifier
  'app/workflows/plan-page.tsx | T', // Stable reference identifier
  'app/workflows/recheck-panel.tsx | T', // Stable reference identifier
  'app/workflows/task-node.tsx | T', // Stable reference identifier
  'app/workflows/task-view.tsx | T', // Stable reference identifier
  'app/workflows/task-view.tsx | · P', // Stable reference identifier
])
const labels = new Set(['aria-label', 'aria-description', 'title', 'placeholder', 'alt'])

it('routes visible text and accessible labels through translation', () => {
  const unexpected: string[] = []
  for (const [file, text] of Object.entries(files)) {
    const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true)
    function check(node: ts.Node) {
      let literal = ''
      if (ts.isJsxText(node)) literal = node.text
      if (ts.isJsxAttribute(node) && labels.has(node.name.getText())) {
        const value = node.initializer
        const base = value && ts.isJsxExpression(value) ? value.expression : value
        if (base && ts.isStringLiteralLike(base)) literal = base.text
      }
      const key = file.slice(3) + ' | ' + literal.trim().replace(/\s+/g, ' ')
      if (/[A-Za-z]/.test(literal) && !exceptions.has(key)) unexpected.push(key)
      ts.forEachChild(node, check)
    }
    check(source)
  }
  expect(unexpected).toEqual([])
})

it('uses logical spacing and alignment in both directions', () => {
  const unexpected: string[] = []
  for (const [file, text] of Object.entries(files)) {
    for (const [token] of text.matchAll(/\b(?:(?:text-(?:left|right)|(?:rounded|border)-[lr])\b|(?:[pm][lr]|left|right)-(?!to-)[\d.\w/]+)\b/g)) {
      // The dialog is centered on the viewport with a physical -translate-x-1/2.
      if (file === '../components/ui/dialog.tsx' && token === 'left-1/2') continue
      unexpected.push(file + ' | ' + token)
    }
  }
  expect(unexpected).toEqual([])
})
