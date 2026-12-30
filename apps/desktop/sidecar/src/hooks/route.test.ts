import { test } from 'node:test';
import assert from 'node:assert/strict';
import { makeRoute } from './route.ts';
import type { HookEvent } from '../protocol.ts';
import { createActivityApp } from '../app.ts';
import { DatabaseSync } from 'node:sqlite';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

function setup() {
  const home = mkdtempSync(join(tmpdir(), 'aylul-route-'));
  const file = join(home, 'aylul.db');
  const app = createActivityApp(file, { now: () => new Date('2026-10-13T19:00:00.000Z'), newId: () => 'id1',
    claudeSettings: join(home, 'settings.json'), hookExe: undefined, backupDir: join(home, 'b'), requestHoldMs: 200, refusalHoldMs: 200 });
  const db = new DatabaseSync(file);
  const store = {
    getSession: (id: string) => app.sessions.list().find(s => s.id === id),
    steps: (id: string) => app.sessions.steps(id),
    addRule: (project: string, rule: string, backup: string, at: string) => {
      const id = 'rule1';
      db.prepare("INSERT INTO rules VALUES (?, ?, ?, ?, 'person', ?)").run(id, project, rule, backup, at);
      return id;
    },
    grantUses: () => db.prepare('SELECT rule_id AS ruleId, session_id AS sessionId, tool_use_id AS toolUseId FROM grant_uses ORDER BY seq').all().map(r => ({ ...r })),
    decisions: () => db.prepare('SELECT outcome FROM decisions ORDER BY seq').all(),
  };
  const route = makeRoute(app);
  return { store, approvals: app.approvals, route };
}
const never = new AbortController().signal;

test('a PostToolUse event saves the session and a trimmed step, and answers at once', async () => {
  const { store, route } = setup();
  const reply = await route({ session_id: 's1', hook_event_name: 'PostToolUse', cwd: 'C:\\p', tool_name: 'Write',
    tool_input: { file_path: 'C:\\p\\a.txt', content: 'SECRET' }, tool_use_id: 't1' }, never);
  assert.deepEqual(reply, {});
  assert.equal(store.getSession('s1')?.lastStep?.target, 'C:\\p\\a.txt');
  assert.equal(JSON.stringify(store.steps('s1')).includes('SECRET'), false);
});

test('a PermissionRequest waits in approvals', async () => {
  const { approvals, route } = setup();
  const reply = route({ session_id: 's1', hook_event_name: 'PermissionRequest', cwd: 'C:\\p', tool_name: 'Bash',
    tool_input: { command: 'npm test' } }, never);
  await new Promise(r => setImmediate(r));
  approvals.answer(approvals.pending()[0].id, 'allow');
  assert.equal(((await reply).output as any).hookSpecificOutput.decision.behavior, 'allow');
});

test('a call covered by a recorded rule is noted as a grant use', async () => {
  const { store, route } = setup();
  const ruleId = store.addRule('C:\\p', 'Bash(npm test)', '', '2026-10-13T18:00:00.000Z');
  await route({ session_id: 's1', hook_event_name: 'PostToolUse', cwd: 'C:\\p\\src', project_dir: 'C:\\p', tool_name: 'Bash',
    tool_input: { command: 'npm test' }, tool_use_id: 't9' }, never);
  await route({ session_id: 's1', hook_event_name: 'PostToolUse', cwd: 'C:\\p', project_dir: 'C:\\p', tool_name: 'Bash',
    tool_input: { command: 'npm run build' }, tool_use_id: 't10' }, never);
  assert.deepEqual(store.grantUses(), [{ ruleId, sessionId: 's1', toolUseId: 't9' }]);
});

test('a step after a terminal answer marks it allowed', async () => {
  const { store, route } = setup();
  const hook = new AbortController();
  const waiting = route({ session_id: 's1', hook_event_name: 'PermissionRequest', cwd: 'C:\\p', tool_name: 'Bash',
    tool_input: { command: 'npm test' } }, hook.signal);
  await new Promise(r => setImmediate(r));
  hook.abort();
  await waiting;
  await route({ session_id: 's1', hook_event_name: 'PostToolUse', cwd: 'C:\\p', tool_name: 'Bash',
    tool_input: { command: 'npm test' }, tool_use_id: 't1' }, never);
  assert.equal(store.decisions()[0].outcome, 'answered_in_terminal_allowed');
});

/** A live session: each call opens a request as Claude Code does, and `send` is any later event of it. */
function live() {
  let n = 0;
  const home = mkdtempSync(join(tmpdir(), 'aylul-live-'));
  const app = createActivityApp(join(home, 'aylul.db'), { now: () => new Date('2026-10-13T19:00:00.000Z'), newId: () => `id${++n}`,
    claudeSettings: join(home, 'settings.json'), hookExe: undefined, backupDir: join(home, 'b'), requestHoldMs: 2000, refusalHoldMs: 2000 });
  const route = makeRoute(app);
  const send = (name: string, more: object = {}, closed: AbortSignal = never) =>
    route({ session_id: 's1', hook_event_name: name, ...more } as HookEvent, closed);
  return { app, send, open: () => app.approvals.pending().map(p => p.id), state: () => app.sessions.list()[0].state };
}
const access = (app: string, more: object = {}) => ({ tool_name: 'mcp__computer-use__request_access', tool_input: { apps: [app] }, ...more });

test('a request leaves when its own call finished, and the other request of the same tool stays', async () => {
  const { send, open } = live();
  const first = send('PermissionRequest', access('Notepad'));
  void send('PermissionRequest', access('Paint'));
  await send('PostToolUse', access('Notepad', { tool_use_id: 't1' }));
  assert.deepEqual(open(), ['id2']);
  assert.deepEqual(await first, {});
});

test('a request leaves when its call ended with an error', async () => {
  const { send, open } = live();
  void send('PermissionRequest', access('Notepad'));
  void send('PermissionRequest', access('Paint'));
  await send('PostToolUseFailure', access('Paint', { tool_use_id: 't2' }));
  assert.deepEqual(open(), ['id1']);
});

test('the end of the turn settles its requests, not those of another session or a background agent', async () => {
  const { send, open } = live();
  void send('PermissionRequest', access('Notepad'));
  void send('PermissionRequest', access('Notepad', { agent_id: 'a1' }));
  void send('PermissionRequest', access('Notepad', { session_id: 's2' }));
  await send('Stop');
  assert.deepEqual(open(), ['id2', 'id3']);
  await send('SessionEnd', { reason: 'clear' });
  assert.deepEqual(open(), ['id2', 'id3']);
  await send('SessionEnd', { reason: 'other' });
  assert.deepEqual(open(), ['id3']);
});

test('one of two identical calls finishing hides neither request, for which one it was is unknown', async () => {
  const { send, open } = live();
  void send('PermissionRequest', access('Notepad'));
  void send('PermissionRequest', access('Notepad'));
  await send('PostToolUse', access('Notepad', { tool_use_id: 't1' }));
  assert.deepEqual(open(), ['id1', 'id2']);
  await send('PostToolUse', access('Notepad', { tool_use_id: 't2' }));
  assert.deepEqual(open(), []);
});

test('the late finish of an allowed call does not hide a new request for the same thing', async () => {
  const { app, send, open } = live();
  void send('PermissionRequest', access('Notepad'));
  app.approvals.answer('id1', 'allow');
  void send('PermissionRequest', access('Notepad'));
  await send('PostToolUse', access('Notepad', { tool_use_id: 't1' }));
  assert.deepEqual(open(), ['id2']);
  await send('PostToolUse', access('Notepad', { tool_use_id: 't2' }));
  assert.deepEqual(open(), []);
});

test('a session stops waiting once its last request is answered, here or in the terminal', async () => {
  const { app, send, state } = live();
  const hook = new AbortController();
  const here = send('PermissionRequest', access('Notepad'));
  const there = send('PermissionRequest', access('Paint'), hook.signal);
  app.approvals.answer('id1', 'allow');
  await here;
  assert.equal(state(), 'waiting');
  hook.abort();
  await there;
  assert.equal(state(), 'running');
});
