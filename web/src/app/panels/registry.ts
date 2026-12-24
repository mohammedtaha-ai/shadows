// One job: the side panels the shell offers, in the order the "+" menu lists them.
//
// To add one, write its component and add one entry here: the shell gives it a tab, a place in the
// menu and in the command palette, and remembers it per session.
import { FileDiff, FolderTree, Globe, Image, Info, Play, ScrollText, Sparkles, SquareTerminal, Terminal, Workflow } from 'lucide-react'
import { lazy } from 'react'
import { definePanel, type PanelContext, type PanelEntry } from './panel'

const inProject = (context: PanelContext) => !context.project.assistant
const inConversation = (context: PanelContext) => context.threadId !== undefined

export const PANELS: readonly PanelEntry[] = [
  definePanel({ id: 'plan', title: 'plan', icon: Workflow, available: inProject,
    component: lazy(() => import('./plan-panel').then(m => ({ default: m.PlanPanel }))) }),
  definePanel({ id: 'mockups', title: 'mockups', icon: Image, available: inProject,
    component: lazy(() => import('./mockups-panel').then(m => ({ default: m.MockupsPanel }))) }),
  definePanel({ id: 'executors', title: 'executors', icon: SquareTerminal, available: inProject,
    component: lazy(() => import('./executors-panel').then(m => ({ default: m.ExecutorsPanel }))) }),
  definePanel({ id: 'run', title: 'run', icon: Play, available: context => inProject(context) && context.project.directory != null,
    component: lazy(() => import('@/app/environment').then(m => ({ default: m.RunPanel }))) }),
  definePanel({ id: 'terminal', title: 'terminal', icon: Terminal, keepMounted: true, available: context => inProject(context) && context.project.directory != null,
    component: lazy(() => import('@/app/terminal').then(m => ({ default: m.TerminalPanel }))) }),
  definePanel({ id: 'files', title: 'files', icon: FolderTree, available: context => inProject(context) && context.project.directory != null,
    component: lazy(() => import('./files-panel').then(m => ({ default: m.FilesPanel }))) }),
  definePanel({ id: 'changes', title: 'changes', icon: FileDiff, available: context => inProject(context) || inConversation(context),
    component: lazy(() => import('./changes-panel').then(m => ({ default: m.ChangesPanel }))) }),
  definePanel({ id: 'browser', title: 'browser', icon: Globe, available: () => true, keepMounted: true,
    component: lazy(() => import('@/app/browser/browser-panel').then(m => ({ default: m.BrowserPanel }))) }),
  definePanel({ id: 'details', title: 'details', icon: Info, available: inConversation,
    component: lazy(() => import('./conversation-slot').then(m => ({ default: m.DetailsSlot }))) }),
  definePanel({ id: 'subagent', title: 'subagent', icon: Sparkles, available: inConversation, transient: true,
    component: lazy(() => import('./conversation-slot').then(m => ({ default: m.SubagentSlot }))) }),
  definePanel({ id: 'record', title: 'record', icon: ScrollText, available: inConversation, transient: true,
    component: lazy(() => import('./conversation-slot').then(m => ({ default: m.RecordSlot }))) }),
]
