# Elon experience: implementation plan

> **For agentic workers:** superpowers:subagent-driven-development. One agent per task, tests first
> (superpowers:test-driven-development), then an independent reviewer. The coordinator alone edits
> `docs/elon-ux/STATUS.md`.

**Goal:** a state the person can trust, agents that work apart from their files by default, and screens built
on both, in Arabic and English.

**Architecture:** the existing modular monolith and React client. New reads compose in `ProjectState`; worktrees
get one leaf service, `core-workspaces`; Runs uses it. The web shows Core's answer and copies no rule.

**Specs:** [work-modes-design.md](work-modes-design.md), and this file's task sections.

## Global constraints

- Work only in `E:\projects\elon\.worktrees\elon-ux`, branch `feature/elon-ux-isolation`. Never push, merge, publish,
  install, or touch `E:\projects\elon`, `.worktrees\next`, ports 4318, 4329, 4331, 5173, 5188, or a process you did
  not start. No real account, key, paid API or download. Cargo runs with `--offline`.
- Memory is tight (about 3 GB free). Cargo: `nice -n 15 cargo … --offline -j 4`, one command at a time; another
  agent's build holds the lock and yours waits, which is normal. Web tests: one file or folder at a time with
  `npx vitest run --maxWorkers=2 <path>`; never the whole suite unless told to.
- Files are edited with the Read/Edit/Write tools, never by shell. UTF-8, no BOM.
- Follow `CLAUDE.md` in the root: owners, contracts, tests that earn their place, comments that say why.
- Never weaken, skip or delete a test to pass. A test that states behaviour this plan changes is changed with it,
  and the report says so.
- Each task ends with a local commit of its own files only: `git add -- <new files>` then
  `git commit --only -m "<type(scope): subject>" -- <exact paths>`, ending with the line
  `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`. Retry on an index lock; never delete one. No
  personal path, name or research evidence in a commit.
- Every string a person reads exists in Arabic and English. Arabic is simple and short. Times and numbers come
  from data; nothing is estimated or invented. A read that failed says so and never looks empty.
- Never call a mode or a guarantee working before its test passes.

## Review focus

1. A person's uncommitted edit is in the way at every step (start, stop, apply, undo, delete): it survives.
2. The daemon dies between two writes (worktree made but no row; branch moved but not recorded).
3. A read is slow or fails: the page says "not read yet", never "nothing".
4. A path with Arabic letters, spaces, or over 200 characters, on Windows.
5. The same button twice, or two windows at once.

## Tasks

### S1. Where everything stands (Core)

Owner: `crates/project-state`. Route `GET /api/standing` → `Standing`. One bounded read per part: a part that errors
or passes 2 seconds is listed in `unread`, and the rest is served.

```rust
pub struct Standing { pub read_at: i64, pub projects: Vec<ProjectStanding>, pub unread: Vec<UnreadPart> } // unread: parts that are not one project's
pub struct ProjectStanding { pub project_id: ProjectId, pub title: String, pub assistant: bool,
    pub waiting: Vec<Waiting>, pub working: Vec<Working>, pub stopped: Vec<Stopped>, pub older_stopped: u32, pub unread: Vec<UnreadPart> }
pub struct UnreadPart { pub part: StandingPart, pub reason: String }            // part: permissions|questions|proposals|plans|turns|runs
pub struct Waiting { pub kind: WaitingKind, pub title: String, pub agent: Option<String>, pub since: i64, pub at: Place }
// WaitingKind: permission | question | vision | map | roadmap | decision | plan | conflict
pub struct Working { pub at: Place, pub title: String, pub agent: String, pub started_at: i64, pub last_sign_at: i64,
    pub doing: Option<String>, pub queued: u32, pub quiet: bool }                // doing: the open tool's title
pub struct Stopped { pub at: Place, pub title: String, pub agent: String, pub how: StoppedHow, pub cause: StopCause,
    pub reason: Option<String>, pub resets_at: Option<i64>, pub ended_at: i64 }  // how: failed|interrupted; cause: sign_in|limit|restart|no_commit|other
pub struct Place { pub thread_id: Option<ThreadId>, pub workflow_id: Option<WorkflowId>, pub version: Option<u32>,
    pub task: Option<u32>, pub attempt_id: Option<AttemptId>, pub request_id: Option<String>, pub item_id: Option<String> }
```

Rules: a turn is `working` while its operation is Pending or Running, unless it holds a permission or an unanswered
question, which is `waiting`. `quiet` when nothing was heard for 5 minutes and no tool is open, or an open tool is older
than 15 minutes. A question counts while unanswered and no later message of the person is in its thread. A plan counts
when its latest version is a Draft with no blocker and its author's thread is not working. `stopped` is a thread whose
latest turn Failed or was Interrupted, and a task not done whose latest attempt failed or was interrupted, in the last
14 days; older ones are only counted. A turn the person cancelled is not `stopped`. The AYLUL project is included, marked
`assistant`. The project stream reports a turn that starts and a question asked or answered, so the web refreshes.

### S2. Readiness and permissions (Core)

- Real sign-in state per harness, asked of the CLI: `signed_in | signed_out | unknown`, on its own route, never on the
  harness list, which must stay fast.
- A held permission carries its project, the agent's own description of the action, the reason it was asked, the tool kind
  and the paths it names, when the adapter sends them.
- What the Claude Code adapter really gives (its `dist`, read 2026-12-25): `claude auth status --json` answers `loggedIn` (it exits 1 when signed out and
  still prints JSON); it also pushes `_auth/status_update` with `kind: "none"`. A permission request holds `toolCallId`, `title` and `rawInput`; the
  `tool_call` sent just before it holds the kind and the locations, matched by that id. The prompt's heading and explanation are not sent to a client of
  our version. "Always allow" is absent when Claude Code judges the rule too wide.
- Lasting approvals ("don't ask again") are listed per project from where Claude Code keeps them, and one can be
  withdrawn. Only entries under `permissions.allow` of the project's local settings file are changed; the rest of the file is kept.

### S3. Who wrote it (Core)

- A file whose content did not change is not a change. A turn is never started by Shadows to ask about files that a
  person, another conversation, or Shadows' own checks may have written; when the writer is unknown the message says
  "unknown", and it waits for the next turn instead of starting one.
- In the shared folder (Direct), stopping an executor sets aside only files its own tool calls wrote. Others stay and are named.

### S4. `core-workspaces` (Core, new leaf crate)

Worktrees, their states, applying, undoing, rejecting, deleting, recovery; settings, permissions and policy. Rules and
states in the spec. Depends on `core-db`, `core-projects` (ids) and `shadows-process` only; it knows nothing of tasks.

```rust
pub struct Workspaces;                       // new(storage, root: PathBuf); root = "<database folder>/workspaces"
pub enum WorkOwner { Task { workflow_id, version, task }, Thread { thread_id } }   // stored as kind + key, one live workspace each
pub enum WorkspaceState { Opening, Open, Ready, Applying, Applied, Undone, Rejected, Deleted }
pub struct Workspace { id, project_id, owner, folder, branch, base, result: Option<String>, stands_on: Vec<WorkspaceId>,
    state, reason: Option<Held>, applied_commit: Option<String>, created_at, updated_at }
pub enum Held { Conflict{files}, ChecksNotPassed{..}, NoChecks, YourEdits{files}, FilesInUse{files}, Policy{rule}, Failed{message} }

open(project: &ProjectFolder, owner, stands_on) -> Opened { workspace, unseen: Vec<String> }  // idempotent per owner
find(&WorkOwner) · get(&id) · list(&ProjectId) · folder_of(&WorkOwner) -> Option<PathBuf>
keep_agent_work(&id, agent) · keep_person_work(&id) -> Option<Commit>      // commits what is uncommitted, by whom
send_ready(&id, result) · send_back(&id)
changes(&id) -> files against the base, who wrote each commit, uncommitted now
prepare(project, &[id]) -> Prepared { id, commit, tree, folder, takes: Vec<WorkspaceId>, conflicts }  // in dependency order
apply(command, &PreparedId) -> Applied | Held ·  undo(command, &id) -> Undone | Held
reject(command, &id, include_dependents) · delete(command, &id) -> Deleted { files, commits, kept_ref }
recover()                                    // on start: finishes or takes back every half-done step
// settings.rs
mode_for(project, role, owner) -> Effective { mode, from: default|project|role|task, stricter_because }
set_mode(command, scope, Option<Mode>) · grant_direct(command, DirectGrant) · withdraw(command, id) · grants(project)
set_policy(command, project, Policy) · judge(&Policy, &Facts) -> Allowed | Waits{rule}
```

`Policy { require_checks: true, max_files, max_lines, sensitive: Vec<String>, allow_new_dependencies: false }`; the sensitive list always holds
`.env*`, key and certificate files, CI workflows and `.git*`, whatever the person adds. Every command carries a `CommandId`.
Commits Shadows makes itself pass `commit.gpgsign=false` so no passphrase prompt can hang; every Git call has a time limit.
A workspace's folder name is short (8 + 8 characters). Only paths the person names in the project's `carry` list (such as `.env`) are copied into a
new workspace; the rest of the ignored files are named as missing, by path, never by content.

### S5. Runs in workspaces (Core)

Start, stop, report, checks, done, recovery and the Planner's reads use the workspace of the work. Then conversations.

**S5a, tasks**

- **A thread owns the folder its session runs in.** `planning_thread.folder` (null: the project's), set before the session first opens and never
  changed after, since a CLI resumes a session only from the folder it began in. `TurnContext` answers that folder, so the harness, the transcript
  and relative tool paths follow it from one place. A recorded folder that is gone is an error, never the project's folder instead.
- **An attempt records how it ran:** `run_attempts.workspace_id` and `mode` (`isolated | direct | autonomous`); a row from before is `direct`.
  `Runs::folder_of(&Attempt)` replaces `Runs::folder(project)` for everything about one attempt; `folder(project)` stays for the project's own folder.
- **Start** asks `mode_for`, opens the workspace (base: HEAD and the waiting results of the tasks it needs), reports the files it will not see,
  checks required inputs there, runs the project's saved setup script there once, and only then spends a token. Uncommitted work of the person inside
  `writes` no longer refuses a Start; it still does in Direct.
- **Stop, failure, restart** commit what is left in the workspace under the agent's name; nothing is lifted out of the person's folder. The saved copies of
  attempts from before this change keep working.
- **Report** is verified in the workspace: on its branch, new since its base, inside `writes`.
- **Checks** run in the workspace. They wait for this work's own executor, not for the whole project to be quiet. One check at a time per project stays.
- **The project's code tools** given to an executor answer from its workspace, or say plainly that they cannot and name the file tools; never from
  the person's folder.
- **Done** frees the scope as before and marks the workspace ready. Autonomous then asks the policy; a waiting reason is stored on the workspace.
- **Accept** (person, or policy) prepares the combined result, runs the checks of the works it takes on that tree unless it is the tree they already
  passed on, then applies. A plan's works can be accepted together, as one combined result.
- **The project recheck** judges what the project holds: applied works in the person's folder. When a plan completes with works still waiting, it runs on the
  combined tree instead and says so.
- **Prompt:** the executor is told it has its own folder, that it commits there, that others work elsewhere, and never `git checkout -- <path>`.
- **Routes** on the existing run and project families: a work's state and changes, accept, reject, undo, send back, take over (where the folder is),
  delete, modes, direct grants, policy. **MCP:** the Planner reads the state; it never accepts, rejects or grants.

**S5b, conversations**

A new conversation whose agent may write opens in its own workspace by the same settings; one that only reads needs none. One begun before this change
stays where its session lives and says so. Its result is reviewed and accepted like a work.

### W1. The conversation tells the truth (web)
Why a turn stopped and what to do next, when a limit ends, drafts that survive a reload, focus that stays, what a permission grants.

### W2. Foundations (web)
Contrast, focus ring, box border, reduced motion, mixed Arabic, reads that hid their failure.

### W3. Start, Today and marks on every row (web), on S1

One reading, one vocabulary, three places. `web/src/api/standing.ts` reads `GET /api/standing`; `home/feed.ts` turns it into what the
pages draw; nothing else decides what waits. It refreshes on the project streams' events and once a minute while the page is visible (silence
sends no event).

- **Words of a state,** the same everywhere, each with an icon and text, never colour alone: *waits for you* (يحتاجك), *working* (يعمل), *quiet since …*
  (صامت منذ), *stopped: signed out / limit until … / cut by a restart / no commit / failed* (توقّف: …), *not read yet* (لم يُقرأ بعد).
- **Start (`/`)** keeps what it is: the box, with the cursor in it. Under the box, when there is something: *Needs you* (at most 4 rows, the oldest
  first, then "all n"), *Stopped* and *Working* folded to one line each that opens in place. When everything was read and nothing waits: one quiet
  line with the time of the reading. When something was not read: that line names it and offers retry. The greeting moves up to make room; the box never
  moves after it is drawn.
- **Today** shows the same in full: needs you, stopped, working (a quiet one says since when and what it was doing), projects, finished lately.
- **Every row opens the exact place:** the permission's card, the question, the plan, the task's attempt.
- **Sidebar:** a conversation's row and a project's heading carry the state's mark and its words for a screen reader. A folded project still shows it.
  The count beside *More* appears when the list is folded too.
- **Permission rows** are answered in place for a one-time choice; a lasting one opens the card.
- Ten projects and twenty agents: rows group by project when more than 8, and the list stays usable by keyboard.
### W4. Modes, review of a work, accept, reject, take over (web), on S5

- **Where the agent writes** is said on every running or finished work and at the top of a conversation: *Separate files* (ملفات منفصلة),
  *Applies by your rules* (يطبّق بقواعدك), *In your folder, by your permission until …* (في مجلدك بإذنك حتى …), with where the setting comes from.
  Never "isolated" or "safe" alone; one line says what is not separated.
- **Review of a work:** what changed and who wrote it (agent, person), its checks and the tree they ran on, what it stands on, what waits
  and why. Actions: *Accept*, *Send back* with words, *Take over* (opens the folder; the agent is told), *Reject*, and after accepting, *Undo*.
  Accept names what comes with it before the last press. A refusal names the files and what to do. Nothing here is one press from loss.
- **Settings** per project and per agent role: mode, policy, copied files, and the list of direct permissions with *Withdraw*. Direct is granted only from a
  dialog that names the agent, the paths and the end.
- A waiting work appears in *Needs you* once its task is judged right.
### W5. Project desk: files, branch, changes, open in the editor (web and Core)

The project's page becomes a desk whose panes follow the work: conversation or agents at the start, and beside it what the person opens (file, changes,
review of a work, terminal, browser, preview, map, design). Panes already exist for most; the desk gives them one switcher, remembers the layout per project,
and opens at the place a row names.

- **Core, in `codebase`:** read one text file with its content hash (bounded size, binary said), save one with the hash it was read at (a changed file
  on disk is a conflict that shows both, never an overwrite), and the folder's branch, ahead and behind, and uncommitted files. Paths stay
  inside the project; ignored secret files are named, not read. Encodings and line ends stay as they were.
- **Two-line fix:** open a file, edit it in a plain editor with line numbers, see the difference, save. No commit unless asked.
- **Open in your editor:** a link by the editor's own address scheme for the file and line, chosen once in settings; and "show in folder" where the desktop offers it.
### A1. AYLUL reads the standing, with sources, for projects the person chose (Core and web)
### R1. Independent review, full gate, trial instance, morning report
