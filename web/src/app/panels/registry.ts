// One job: the side panels the shell offers, in the order the "+" menu lists them.
//
// To add one, write its component and add one entry here: the shell gives it a tab, a place in the
// menu and in the command palette, and remembers it per session.
import { Activity, FileDiff, FolderTree, Globe, Image, Info, Play, ScrollText, Sparkles, SquareTerminal, Terminal, Workflow } from 'lucide-react'
import { lazy } from 'react'
import { definePanel, type PanelContext, type PanelEntry } from './panel'

const inProject = (context: PanelContext) => !context.project.assistant
const inConversation = (context: PanelContext) => context.threadId !== undefined

export const PANELS: readonly PanelEntry[] = [
  definePanel({ id: 'activity', title: 'Activity', icon: Activity, available: inProject,
    component: lazy(() => import('./activity/activity-panel').then(m => ({ default: m.ActivityPanel }))) }),
  definePanel({ id: 'plan', title: 'Plan', icon: Workflow, available: inProject,
    component: lazy(() => import('./plan-panel').then(m => ({ default: m.PlanPanel }))) }),
  definePanel({ id: 'mockups', title: 'Mockups', icon: Image, available: inProject,
    component: lazy(() => import('./mockups-panel').then(m => ({ default: m.MockupsPanel }))) }),
  definePanel({ id: 'executors', title: 'Executors', icon: SquareTerminal, available: inProject,
    component: lazy(() => import('./executors-panel').then(m => ({ default: m.ExecutorsPanel }))) }),
  definePanel({ id: 'run', title: 'Run', icon: Play, available: context => inProject(context) && context.project.directory != null,
    component: lazy(() => import('@/app/environment').then(m => ({ default: m.RunPanel }))) }),
  definePanel({ id: 'terminal', title: 'Terminal', icon: Terminal, keepMounted: true, available: context => inProject(context) && context.project.directory != null,
    component: lazy(() => import('@/app/terminal').then(m => ({ default: m.TerminalPanel }))) }),
  definePanel({ id: 'files', title: 'Files', icon: FolderTree, available: context => inProject(context) && context.project.directory != null,
    component: lazy(() => import('./files-panel').then(m => ({ default: m.FilesPanel }))) }),
  definePanel({ id: 'changes', title: 'Changes', icon: FileDiff, available: context => inProject(context) || inConversation(context),
    component: lazy(() => import('./changes-panel').then(m => ({ default: m.ChangesPanel }))) }),
  definePanel({ id: 'browser', title: 'Browser', icon: Globe, available: () => true, keepMounted: true,
    component: lazy(() => import('@/app/browser/browser-panel').then(m => ({ default: m.BrowserPanel }))) }),
  definePanel({ id: 'details', title: 'Details', icon: Info, available: inConversation,
    component: lazy(() => import('./conversation-slot').then(m => ({ default: m.DetailsSlot }))) }),
  definePanel({ id: 'subagent', title: 'Subagent', icon: Sparkles, available: inConversation, transient: true,
    component: lazy(() => import('./conversation-slot').then(m => ({ default: m.SubagentSlot }))) }),
  definePanel({ id: 'record', title: 'What was sent', icon: ScrollText, available: inConversation, transient: true,
    component: lazy(() => import('./conversation-slot').then(m => ({ default: m.RecordSlot }))) }),
]
