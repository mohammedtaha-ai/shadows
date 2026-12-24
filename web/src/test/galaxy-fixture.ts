// One job: sample projects for the galaxy — a realistic one and one with thousands of tasks. Test-only.

import type { Galaxy, GalaxyLink, GalaxyNode, GalaxyState } from '@/api/galaxy'

type PartSpec = [id: string, title: string, parent: string | null, state: GalaxyState]

const PARTS: PartSpec[] = [
  ['backend', 'Backend', null, 'running'],
  ['reports', 'إرسال البلاغات', 'backend', 'running'],
  ['identity', 'Identity and access', 'backend', 'done'],
  ['frontend', 'واجهة الويب', null, 'approved'],
  ['mobile', 'Mobile app', 'frontend', 'draft'],
  ['database', 'Database', null, 'done'],
  ['integrations', 'التكاملات الخارجية', null, 'waiting'],
  ['infra', 'Infrastructure', null, 'ready'],
]

const OUTCOMES: [string, string, GalaxyState][] = [
  ['reports', 'يرسل المواطن بلاغا بالصور', 'running'],
  ['identity', 'Sign in with a phone number', 'done'],
  ['frontend', 'لوحة متابعة البلاغات', 'approved'],
  ['mobile', 'Offline drafts', 'idea'],
  ['integrations', 'SMS notice on status change', 'waiting'],
  ['infra', 'Nightly backups', 'ready'],
]

const PLANS: [outcome: number, title: string, done: number, state: GalaxyState][] = [
  [0, 'خطة استقبال البلاغ', 7, 'running'],
  [1, 'Sign-in and sessions', 12, 'done'],
  [2, 'Follow-up dashboard', 0, 'approved'],
  [4, 'رسائل SMS', 3, 'waiting'],
  [5, 'Backups and restore', 0, 'ready'],
]

const SCREENS: [part: string, title: string, state: GalaxyState][] = [
  ['frontend', 'لوحة القيادة', 'approved'], ['frontend', 'قائمة البلاغات', 'running'], ['frontend', 'تفاصيل البلاغ', 'approved'],
  ['frontend', 'Map of reports', 'draft'], ['frontend', 'Users', 'done'], ['frontend', 'Roles', 'gap'], ['frontend', 'Settings', 'idea'],
  ['mobile', 'Welcome', 'done'], ['mobile', 'تسجيل الدخول', 'done'], ['mobile', 'بلاغ جديد', 'running'], ['mobile', 'Camera', 'approved'],
  ['mobile', 'My reports', 'draft'], ['mobile', 'Notifications', 'waiting'], ['mobile', 'Profile', 'done'], ['mobile', 'Help', 'idea'],
  ['reports', 'Operator queue', 'approved'], ['reports', 'Assign to team', 'gap'], ['identity', 'Verify code', 'done'],
  ['integrations', 'Gateway status', 'draft'], ['infra', 'Health', 'ready'],
]

const TABLES: [part: string, name: string, state: GalaxyState][] = [
  ['database', 'users', 'done'], ['database', 'sessions', 'done'], ['database', 'roles', 'done'], ['database', 'reports', 'running'],
  ['database', 'report_photos', 'running'], ['database', 'report_events', 'approved'], ['database', 'teams', 'approved'],
  ['database', 'assignments', 'gap'], ['database', 'locations', 'done'], ['database', 'categories', 'done'],
  ['database', 'notifications', 'waiting'], ['database', 'sms_outbox', 'waiting'], ['database', 'attachments', 'draft'],
  ['database', 'audit_log', 'idea'], ['database', 'settings', 'done'],
]

const TASKS = [
  'Add the migration', 'استقبال الصور وتخزينها', 'Validate the request', 'كتابة خدمة الإرسال', 'Add the HTTP route',
  'Test a real upload', 'Show errors to the person', 'Index by location', 'إشعار المشغل', 'Retry a lost send', 'Record the audit entry', 'Review the screen',
]

function taskState(number: number, done: number, plan: GalaxyState): GalaxyState {
  if (number <= done) return 'done'
  if (number === done + 1) return plan === 'running' ? 'running' : plan === 'waiting' ? 'waiting' : 'ready'
  if (plan === 'running' && number === done + 2) return 'running'
  return plan === 'done' ? 'done' : 'approved'
}

/** `perPlan` tasks in each of the five plans: 12 is a realistic project, 400 the stress one. */
export function galaxyFixture(perPlan = 12): Galaxy {
  const nodes: GalaxyNode[] = []
  const links: GalaxyLink[] = []
  for (const [id, title, parent, state] of PARTS) {
    nodes.push({ id: `part:${id}`, kind: 'part', parent: parent && `part:${parent}`, title, state, progress: null, ref: { part_id: id } })
  }
  OUTCOMES.forEach(([part, title, state], i) => {
    nodes.push({ id: `outcome:O${i}`, kind: 'outcome', parent: `part:${part}`, title, state, progress: null, ref: { outcome_id: `O${i}` } })
  })
  SCREENS.forEach(([part, title, state], i) => {
    nodes.push({ id: `screen:S${i}`, kind: 'screen', parent: `part:${part}`, title, state, progress: null, ref: { element_id: `S${i}` } })
  })
  TABLES.forEach(([part, title, state], i) => {
    nodes.push({ id: `table:T${i}`, kind: 'table', parent: `part:${part}`, title, state, progress: null, ref: { element_id: `T${i}` } })
  })
  PLANS.forEach(([outcome, title, done12, state], p) => {
    const done = state === 'done' ? perPlan : Math.round((done12 / 12) * perPlan)
    const plan = `plan:W${p}`
    nodes.push({ id: plan, kind: 'plan', parent: `part:${OUTCOMES[outcome]![0]}`, title, state, progress: { done, total: perPlan }, ref: { workflow_id: `W${p}`, version: 1 } })
    links.push({ from: plan, to: `outcome:O${outcome}`, kind: 'serves' })
    for (let n = 1; n <= perPlan; n++) {
      const id = `task:W${p}:${n}`
      nodes.push({ id, kind: 'task', parent: plan, title: TASKS[(n - 1) % TASKS.length]! + (n > TASKS.length ? ` ${n}` : ''), state: taskState(n, done, state), progress: null, ref: { workflow_id: `W${p}`, version: 1, task: n } })
      if (n > 1 && n <= 12) links.push({ from: id, to: `task:W${p}:${n - 1}`, kind: 'needs' })
    }
  })
  const link = (from: string, to: string, kind: GalaxyLink['kind']) => links.push({ from, to, kind })
  link('screen:S0', 'screen:S1', 'leads_to'); link('screen:S1', 'screen:S2', 'leads_to'); link('screen:S8', 'screen:S9', 'leads_to')
  link('screen:S9', 'screen:S10', 'leads_to'); link('screen:S1', 'table:T3', 'references'); link('screen:S9', 'table:T3', 'references')
  link('screen:S9', 'table:T4', 'references'); link('screen:S4', 'table:T0', 'references'); link('screen:S5', 'table:T2', 'references')
  link('table:T4', 'table:T3', 'references'); link('table:T1', 'table:T0', 'references'); link('table:T7', 'table:T6', 'references')
  link('task:W0:1', 'table:T3', 'builds'); link('task:W0:2', 'table:T4', 'builds'); link('task:W0:8', 'screen:S9', 'builds')
  link('task:W3:4', 'table:T11', 'builds'); link('plan:W0', 'plan:W1', 'needs'); link('plan:W3', 'plan:W0', 'needs')
  return { project: { id: 'p1', name: 'بلاغات — Balaghat' }, nodes, links, truncated: false }
}
