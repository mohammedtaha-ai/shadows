# Executors: running an approved plan's tasks

- Date: 2026-11-08
- Status: **approved** by Mohammed on 2026-11-08; built: slices 0 to 6 on `main` (PRs #64 to #70, last at `449d4f95`) and the executor choice per task with the Codex protocol check (PR #71, `0e281585`). Earlier amendments follow.
  The 2026-11-08 approval was in conversation, after a brainstorm with the
  controller; `core-runs` (§9) and the controller's calls (§12) approved with it. Amended
  2026-11-09 by Mohammed: the executor makes its own commit and reports it (§7). Amended
  2026-11-11 by Mohammed: the executor runs in `auto` from one file (§7); the Planner starts,
  judges and continues tasks in place of the critic and the ladder (§5.1), with three
  additions per task, a lessons record and one review path; setup comes first, as a plan the
  Planner runs (§5.2).
- Builds on, and does not replace:
  - Core vision §2 (bounded executors who ask Shadows), §3 (a failing test that belongs to
    another task), §5 (the escalation ladder), §6 (executors and critics) — `docs/core/vision.md`;
  - §17 task contracts and evidence (`docs/core/specs/2026-10-01-task-contracts-and-evidence-design.md`);
  - §19 profiles and the critic (`docs/core/specs/2026-10-03-agent-profiles-and-extensions-design.md`);
  - the agent messaging spec, slice 2 (`docs/backend/specs/2026-11-03-agent-messaging-design.md`);
  - the planner context spec, slice 4 `Plans::owner_thread`
    (`docs/backend/specs/2026-11-04-planner-context-design.md`).
- Roadmap: Stage 4, "Executors and verification" (`docs/core/roadmap.md`).

## 1. Why

Planning is built: an idea becomes a vision, a map, a roadmap and approved plans whose tasks
say what they do, where they write and how they are accepted. Nothing runs those tasks yet.
Mohammed opens an approved plan, looks at T1 "Scaffold the Laravel application in backend/",
and has no button that does it.

This spec gives that button. Mohammed presses Start on a task; an executor agent receives that
task and only that task, does the work inside the task's write scope, commits it and reports. A
critic checks the commit against the task's acceptance items. A failure goes to the Planner,
which retries, investigates or stops, and Mohammed hears only when the work cannot go on.

## 2. Decisions

Mohammed's, 2026-11-08, in conversation unless marked as the controller's call.

| # | Decision |
|---|---|
| D1 | A task whose `needs` links are not complete waits; its Start is disabled with the waiting task named. |
| D2 | Independent tasks run **at the same time**, from the first release. This replaces the roadmap's "serial first, concurrency at Stage 8" and vision §6's "initial execution remains serial". |
| D3 | Concurrent tasks run **in the same project folder**, not in separate worktrees. Their declared `writes` keep them apart. On this branch a folder of its own is the default instead (§6). |
| D4 | A test that fails because another task's code is missing is not the executor's fault. It is pending on that task (vision §3). |
| D5 | The task opens on **its own page** with tabs: Details, Run, Diff, Report (mockup "A", chosen 2026-11-08). |
| D6 | Each task stores its executor's CLI, model and effort. The Planner proposes them and Mohammed edits them on the task page. The latest saved choice is used at Start. Its lineage follows copied tasks across versions. A replacement starts without a choice. |
| D7 | No manager in the first release. A failure reaches **the Planner**: the conversation that wrote the plan. |
| D8 | The Planner retries on its own. The ladder is §5 below: two attempts, then the Planner investigates, then one directed attempt, then Mohammed. |
| D9 | A retry or a directed fix is sent **into the same executor session**, so the executor keeps what it did and what it was told. |
| D10 | **Each executor commits its own work.** The critic reviews that commit. |
| D11 | One built-in executor profile and one built-in critic profile, with no Dashboard to edit them yet. |
| D12 | The profiles live **inside Shadows**, as the Planner does: Shadows sends their instructions and gives them their tools over MCP with a grant scoped to the task. Nothing is written into the person's project folder except the task's own code. |

## 3. Goals, non-goals, anti-goals

**Goals**

1. Start any ready task of a frozen (Approved) plan version from its task page.
2. Run independent ready tasks concurrently in the project folder, never two whose `writes` intersect.
3. The executor receives the task, not the plan: goal, reads, writes, acceptance, the links it
   waits on, and the project's structure. It asks Shadows "where is X?" instead of crawling.
4. Each attempt ends in a commit containing only paths inside the task's `writes`.
5. A critic reviews that commit and marks each acceptance item met, not met, or pending on another task.
6. Failures climb the ladder in §5 without Mohammed until it reaches him.
7. Everything survives a daemon restart: no lost attempt, no duplicate run, no duplicate commit.

**Non-goals (later work)**

- The manager (messaging slice 3) and its authority.
- Profiles edited in the Dashboard, specialists (library reviewer, researcher), per-role extensions (§19).
- §17's richer contract fields (`target_symbols`, `interface_contract`, `invariants`, ...).
  The first release runs on today's `TaskContent`: goal, reads, writes, acceptance, phases, links.
- Codex as an executor harness. It joins when the Codex harness lands (B-85 to B-88).
- Worktrees, merges, pushes, branches per task.

**Anti-goals: a failure even if it works**

- A commit that carries a path outside its task's `writes`, or another task's files.
- An executor that builds another task's part or writes mocks to make its tests pass.
- A critic PASS on changes it did not see, or a pass inferred from the executor saying "done".
- A retry loop with no end, or the Planner approving its own plan change.
- Anything written into the person's project that is not the task's code (`.claude/`, prompts, profiles).

## 4. What the person sees

### The task page (D5)

A new route for one task of one plan version. The current plan page's task panel links to it.

- **Header, always visible:** plan › task number and title; the task's status; the tasks it
  waits on, each with its state (`needs T1 ✓`); Start, or Stop while it runs.
- **Details:** goal; writes and reads; executor and critic, each with a model selector that
  starts on the task's suggested model (D6); acceptance items with their marks.
- **Run:** the live executor and critic sessions, streamed with the conversation view's existing
  entry rendering.
- **Diff:** the task's commits, newest first, with each file's diff.
- **Report:** each attempt's executor report and critic verdict; the Planner's decision on a
  failure; the reason when the task stopped for Mohammed.
- **What an attempt spent** (Mohammed, 2026-12-07): each attempt shows its tokens (input,
  output, cache read and cache write, output apart from cache reads), its tool calls, its
  executor time, and how long its checks waited and ran; the plan page shows the plan's total.
  Tokens and tool calls are read from the executor CLI's own transcript each time they are shown,
  never written to Shadows' database: Claude Code's session file under its configuration folder,
  Codex's rollout file under its home. An attempt's share of a session is the entries of its own
  turn (its operation), never a question asked of its executor on the same thread; while the
  turn runs, it reads what the transcript holds so far, marked as such. A transcript that is gone (Claude Code
  removes old ones) or that Shadows cannot read reads "unknown"; nothing is guessed. The times
  come from the attempt and its check rows. The Planner and an external agent read the same
  answer through `plan_usage`.

### The plan page

The header's progress ("N tasks · M done") and the per-task marks become real: they read
Core's task status. This answers the two shared requests waiting since 2026-11-02:
`plan-task-status.md` and `acceptance-ticks.md` (§9), both at `e78e07dc`. Not built yet: the plan
page still shows its `Planned` block; both are rows of [Core future](../../core/future.md).

**Progress reaches the project stream** (2026-11-20, from the frontend's review of the project
state request). Every write that changes what a task's progress answers (`Runs::progress`: an
attempt inserted, an attempt's state changed by its report, its end, a Stop, a startup's
interruption, and a done or not-done mark) and every write that changes what the task page
reads of an attempt (one of its check rows finished, its conflict recorded or its delivery moved
from pending; a recheck row is not one) journals `TaskProgressChanged { project_id,
workflow_id, version, task, attempt_id }` in that same write. `attempt_id` is null for a mark.
Runs journals it, and a replay journals nothing. The project event tail carries it, so a project
view refreshes progress without following each executor's thread. Plan:
`docs/backend/plans/2026-11-19-code-record-2a.md` at `4d69977d`, B-187 and B-180.

## 5. One task's life

```text
Start (person)  ─►  attempt 1: executor works, commits
                       └─► critic reviews the commit
                             ├─ PASS ─► task done; dependants become ready
                             └─ FAIL ─► Planner notified
                                         └─► attempt 2 in the same session, with the critic's findings
                                               └─► critic ─ PASS ─► done
                                                         └─ FAIL ─► Planner investigates the code
                                                                     ├─ found ─► attempt 3, same session,
                                                                     │           with a precise instruction
                                                                     │             └─► critic ─ PASS ─► done
                                                                     │                       └─ FAIL ─► stop, Mohammed
                                                                     └─ not found ─► stop, Mohammed
```

At every FAIL the Planner may decide instead that **the plan is wrong**. It then edits only the
affected tasks in a Draft of the next version, with its reason; every task of the plan stops
(§12, "When the plan is wrong"); approving that Draft stays Mohammed's (§24 person authority).
The Planner never approves a plan.

**Attempts.** Each attempt is its own record (§17.4: a retry is a new attempt, never a reset).
Attempts 2 and 3 continue the same executor session (D9). The cap is three attempts per task
start; a fourth needs Mohammed's Start. This is the controller's reading of D8; Mohammed
confirms it with this spec.

**Stop.** Mohammed may Stop at any time. Stop cancels the running turn and confirms it ended,
as the Planner's Stop does today. An attempt stopped before its commit has no commit; its
working-tree changes are set aside as below.

**What an attempt leaves (amended 2026-12-25).** An attempt that ends without a commit, by Stop,
a failed turn or a conflict, has the uncommitted files it wrote inside its `writes` set aside
before its scope is freed.

- It wrote a file when one of its own finished tool calls names the path, or when the file was
  put back for it and is as it was left. Every other changed file inside its `writes` stays in
  the folder as it is and is named: the person works in the same folder, and it may be theirs.
  What a command wrote is among these, because a command names no file.
- The copy is a commit under `refs/shadows/saved/<attempt id>`: in no branch, and not in the
  person's stash list. What was staged is kept as the copy's second parent. A file that Git would
  write back with other line endings is kept with its own bytes too, and comes back with them.
- Each file is recorded, then copied, then put back as HEAD has it. A failed copy changes no
  file. A file changed after the copy is left as it is, and the attempt's record says so.
- Files outside `writes`, the person's staged files and stashes, the branch and HEAD are never
  touched. A committed attempt saves nothing.
- A check blocked by another task's paths names the holding attempt, or a released attempt
  if both the folder and staged versions still match a leftover it wrote. Otherwise the source
  is unknown. The inconclusive verdict and retry rules stay the same.
- The file list reads the captured contract, writes and up to 500 changes in path order with
  their source. A folder observation shows scope only. A leftover that differs in the folder
  or in the index has an unknown source.
- The Planner and the external author hear how many files were set aside for the next Start.
  The notice card lists these separately from paths left in the folder.
- Stop does not wait for a running check: the scope stays held until the check ends, then the
  files are set aside.

**The next attempt gets them back (amended 2026-12-21).** When the same task starts again, in this
version or a later one that carries it (recorded ancestry, not the number), its newest copy is put
back after the start is admitted and before the session opens. The first prompt names the attempt
that left the files.

- It is all or nothing. Start is refused with `saved_clash` while a saved file has uncommitted
  changes in the folder, was committed since, or is outside this version's `writes`; the task page
  names each file with its reason.
- The person clears those files, or starts without the saved ones (`without_saved`). That is
  recorded, no later start asks again, and the copy stays. A project agent has no such choice.
- A return that fails halfway is undone, the attempt is `Failed` with the reason, and the copy stays
  whole. When the undo fails too, the scope stays held until a Stop or a restart undoes it.

### 5.1 The Planner judges (Mohammed, 2026-11-11)

Evidence: the first run of slice 1 on a real Go project. T1 committed and said its Compose file
starts PostgreSQL and Redis, but only ran `docker-compose config -q`. T2 committed with a report
saying its pool test skipped, so two of its three acceptance items were never checked. Nobody
read either report and acted. The folder was not a git repository, so Start was refused until
Mohammed ran `git init` by hand.

This replaces the critic (§8 "Critic session", §10 slice 2's critic) and the ladder (D8, the
diagram above, §8 "The Planner on a failure", §12.4, §10 slice 3). D7 and D9 stand.

- **The Planner starts a task** with `task_start`, which calls the method the Start button
  calls; only the Planner of the plan's project may. It starts a task when the person asks it
  to run one.
- **After a done mark the Planner moves on by itself** (Mohammed, 2026-11-11). Marking a task
  done answers `next`: the lowest-numbered task of that version that has never run and that
  Start allows now (its needs links done, no overlap, a clean folder). The Planner starts it at
  once without waiting for the person. A task that already ran, done or failed, is never
  offered; a failure goes to the person.
- **The Planner hears how each attempt ended.** When an attempt's turn ends with an accepted
  commit, or fails without one, Runs puts a message in the plan's own conversation
  (`written_by`'s thread) naming the task, the commit, the files it changed and the executor's
  report, or the failure. It is a waiting message: a busy Planner reads it when its turn ends,
  and a restart does not lose it. It arrives in the executor's name (Mohammed, 2026-11-11): its
  entry stays the turn's `UserMessage`, written by `Executor` and the attempt's executor thread
  with a card of its facts (task, attempt, model, outcome, commit, the full report), so the page
  draws it inside the Planner's activity, never as the person's message; the model reads the
  same text as before. The turn it starts runs under the executor's principal, never the
  person's, and Grants refuses any approval (vision, map, roadmap, plan) in a turn that holds no
  message from the person. A waiting notice cannot be removed from the queue
  (`QUEUED_NOTICE_KEPT`); the person's own waiting messages can.
  **Changed on this branch, 2026-12-25; Mohammed has not reviewed it.** That the person stopped
  an attempt starts no turn: whoever stops what works does not ask for the next thing to begin.
  The Planner hears it inside the next turn it has. An attempt that ended by itself, was cut by a
  restart, or was stopped by Shadows, as when a permission to write in the project's folder ends,
  is told at once as before.
- **A committed attempt waits for the judgment.** Its session stays open and its `writes` stay
  held until the task is marked done or the attempt is stopped. This replaces "a committed
  attempt holds its scope until its turn has ended".
- **The Planner judges** the commit against the task's acceptance items by reading what it
  changed, with its own tools (Mohammed, 2026-11-11): `task_diff`, the latest committed
  attempt's files with their patches, and `task_file`, any file inside the task's `writes` as
  that commit holds it. They call Runs' `diff` and `file`, the methods the task page's Diff tab
  reads. The Planner never asks the executor for file contents, and the executor's report
  carries what the commit cannot show: the commands it ran and their results. Evidence: the
  slice 1b trial on `testing3` spent two of T2's three additions asking for the committed
  files.
- **The Planner reads the code before it plans** (Mohammed, 2026-11-11), on every harness:
  before a task names a file, a function, a class or a layer, it reads the manifest, the
  composition root, the folders of the layers the task works in and every file the task
  modifies. It stays an instruction: Shadows sees reads only as tool calls (a Codex read is a
  shell command line), so a check would be a guess that refuses honest edits.
- **An executor's commit changes something** (Mohammed, 2026-11-11). `report` refuses a
  commit that changes no file (`empty_commit`); the attempt stays Running. An executor with
  nothing to change commits nothing and ends; the attempt fails "ended without a commit" and
  the Planner's notice carries the executor's last message. An addition asks for a change,
  never a question. `project_git_init`'s empty first commit is not a report. It marks the task done (`task_done`), which closes the session and frees the scope;
  or it sends an **addition** (`task_amend`): what is missing or must be extended. The Planner
  may also take a done mark back.
- **An addition continues the executor in its session.** It is a new attempt on the same
  executor thread, carrying the addition's text; the attempt before it keeps its commit and
  report. The addition is recorded on the task through its attempts. There is no new plan
  version and no approval: the frozen version does not change. Runs owns it, as it owns the
  done marks of a frozen version.
- **A new version keeps the done marks of the tasks it did not change** (Mohammed, 2026-12-21,
  after the Nabd run reset T1–T7 to not done on every v2). A task with no mark of its own in a
  version reads the done mark of its copy in the nearest earlier version (Plans' lineage) while
  that copy's content is the same as the task's, its number aside: the task page, the plan's
  progress, `needs` and "the plan is complete" all read it, with the reason "carried from vN".
  A copy marked not done, or changed, carries nothing; an unmarked one defers to the version
  before it. A mark of the task's own in the new version overrides it. Nothing is written: Plans
  approves versions and Runs only reads them, so the carry is how Runs reads its marks.
- **The Planner can make the folder a git repository** (`project_git_init`): `git init` and a
  first commit made in Shadows' name, refused when the folder is already inside one. The first
  commit takes the files the folder already holds, leaving out what git ignores (an empty
  folder gets an empty commit; Mohammed, 2026-11-11) and what Code's inventory classes as
  secret or dependency (Mohammed, 2026-11-12): those stay in the folder untracked, listed in
  `.git/info/exclude`. Runs reads the inventory through Code. It writes no file; starter files stay a
  task's work. Git belongs to Runs (§12.2).

- **Three additions per task start** (Mohammed, 2026-11-11). A fourth is refused: Runs stops
  the waiting attempt (its commit stays; its session closes and its scope is freed) and the
  task goes back to the person. A new Start begins a new count.
- **A task stopped on the cap leaves a lessons record** (Mohammed, 2026-11-11), a JSON record
  Runs keeps to improve Shadows: the plan version and task, each attempt of the chain with its
  addition (what was missing), commit and report, the shell commands the executor ran (their
  titles, status and error, from the executor thread's tool-call entries; their output is not
  stored), and two texts the Planner writes with `task_lessons`: what stopped the work, and
  what the plan should have said so the executor need not have come back.

**One review path** (Mohammed, 2026-11-11). An attempt's end reaches a judgment by one road:
Runs' watcher sees the turn end → `Runs::notify` hands the attempt on → the Planner judges →
`task_done` (`mark_done`, which the person's done mark also calls) or `task_amend` (`amend`).
Nothing else marks a task done or continues it. **A reviewer plugs in at `notify`:** a critic
(or any third agent) would be started there on the attempt's commit, and its findings would
join the same notice, so the Planner still decides and nothing after `notify` changes. No
hook, trait or field exists for it until that reviewer is built.

> **OPEN: does the critic come back?** The Planner's judgment replaces it. Closed when a real
> run shows the Planner marking done work that does not hold, which is the critic's case; it
> then plugs in at `notify` as above.

### 5.2 Setup before detailed planning (Mohammed, 2026-11-11)

Setup belongs to the Planner and comes first: once the roadmap is approved, the Planner makes
the folder a git repository if it is not one, then writes and runs a **setup plan** that
brings the environment (database and service containers) and the initial structure (the
framework's scaffold, in each runnable part's folder as the map places it). Only when it is
done does the Planner refresh the file listing and plan the detailed work on the files that
appeared. Executors then build features.

The setup is an ordinary plan run through §5.1: its tasks are executor attempts the Planner
starts and judges, and **each lands as a reported commit**, so no file appears in the folder
without a commit as its source. The Planner itself writes no project file. (Mohammed,
2026-11-13: the Planner has a shell for installing and the environment; a project file it
changes anyway is noted with its reason, or Shadows asks it why at the end of its turn:
[language servers design](2026-11-13-language-servers-design.md), decisions 7 to 9.) This replaces the separate
preparation worker the local delivery draft planned (its B-100 to B-102).

**Binary files in setup only** (Mohammed, 2026-11-11). A scaffold may bring binary files (an
icon). A task of a setup plan may commit them; every other task's commit with a binary file is
refused, as §7 says. A task is a setup task when its plan version's title is `Setup` (trimmed,
any case), the title the Planner is told to give it: no new field marks it.

> **OPEN: is "setup first" enforced?** Only the Planner's instructions order it; nothing
> refuses a detailed plan while the setup plan is not done. Closed when a real run shows the
> Planner planning in detail before its setup is done.

### 5.3 The Planner messages a task's agent (Mohammed, 2026-11-14)

The Planner can send a task's executor a plain message, such as "why did you choose this?" or
"which tests did you run?", and the executor answers in plain words. It is a conversation, not
work: it changes no plan, task or attempt, opens no new attempt and does not count against the
task's three additions. Its tool is `message_agent`; the answer reaches the Planner as
"Reply from task agent · T<n>".

- **Any time.** While the executor's turn runs, the message waits in its queue until that turn
  ends, then the executor answers and carries on, as a message to Claude Code waits while it
  works. After the turn ended (committed, failed or stopped) it is answered at once.
- **After a done mark too.** Shadows reopens the executor's session for the message, as an
  addition already does (`run_turn` reopens a closed or gone session).
- **One road back.** The reply reaches the plan's Planner through the existing notice path
  (`Turns::queue_notice`, in the executor's name, never a person's message), with its own card.
- **No read-only enforcement.** A question is a question, and the executor is trusted to answer
  it. The reported commit stays the write boundary: a file the executor changes while answering
  shows as uncommitted inside its writes, which the next Start or report refuses.
- **One message at a time per agent, in order.** Whether the agent is busy is read from its
  thread's running turn, never from its attempt's state (an attempt is `committed` while its turn
  still ends). An addition sent while the agent answers a message is refused until the reply
  arrives, a return after failed checks (§5.4) waits for the reply's turn to end, and a done
  mark waits for the reply before it closes the session. The same text sent
  again to the same attempt before its reply is the same message; after the reply it is a new
  question (MCP carries no command id, as for `task_start`).
- **The Planner only, for now.** The person asking a task's agent from the task page, and other
  askers, come later with their own additions (Mohammed, 2026-11-14).

### 5.4 Checks Shadows runs (Mohammed, 2026-11-15)

A task's acceptance items say what must hold; until now the executor ran what it chose and its
report was the only evidence. A task now carries **checks**: commands the executor runs while it
works, and Shadows runs again to confirm, so the Planner judges on results Shadows recorded, not on
the agent's word. This replaces the critic's evidence role (§5.1 already replaced its judgment).

- **The Planner writes them.** A task's contract holds `checks`, each a command (a program and
  its arguments, never a shell line), an optional folder inside the project, an optional time
  limit, and the acceptance items it proves. A task with no command that can prove it has none.
- **The executor runs them itself, while it works,** and fixes what fails in its own files before
  it commits. Executors run their checks at the same time. A lock, busy or port error means
  another executor is checking: it goes on writing its code and tries again later, and never
  counts it as a failure. When its work is done and the checks still cannot run, it commits and
  reports them `not_run`. Its report gives each check's outcome.
- **Then Shadows confirms, once the project is quiet.** After the attempt's turn ends committed,
  Runs waits until no executor turn runs in the project, so no other task's unfinished files are
  in the folder, then runs the task's checks, and the checks of the tasks whose outputs it uses
  (its `uses`), one at a time. Each result records its outcome, exit code, HEAD before and after,
  the end of its output, and whether it matches what the executor reported. The Planner's notice
  carries the results after that. A check of an earlier task is not run again for a later task
  that does not use it: its record stands.
- **A check that does not pass goes back to the executor first** (Mohammed, 2026-11-15). When
  Shadows' run fails, times out or is inconclusive, Runs sends the same executor, in its own
  session, the results and "the project is free now: run the checks and finish", as a new attempt
  that is not one of the Planner's three additions. Its commit is confirmed again; when nothing
  needed changing, it reports the same commit, which is confirmed again as it is. Only the task's
  latest attempt is ever notified, also after a restart. After two such
  returns the attempt goes to the Planner with the results, which judges: an addition, done with
  a reason, or a stop. What passes is decided by Shadows' run, never by the executor's report.
- **Outcomes:** passed, failed, timed out, inconclusive, or not run (the program could not start).
  A HEAD that moved, or a file whose content changed while a check ran, makes it inconclusive;
  so does an uncommitted change inside any task's `writes` in the project's plans when the check
  starts, such as the files a stopped attempt left: the result would not prove the committed code.
  Files outside every task's `writes` (the person's own) do not count. Only passed counts
  as passed. A flaky check shows as a mismatch with the executor's report, for the Planner to judge.
- **A check that judged nothing is not a pass** (2026-12-25, [plan](../../elon-ux/plan.md) H1). A
  `contract` check that could not run, and a command that ended well while its runner says that no
  test ran, **proved nothing**. It is served on the check's row beside its outcome, which stays
  what the program answered. The runner is read only when the command is plainly one known runner
  and nothing else: a false alarm on a good check costs more than a miss. The wait ends, the
  Planner is told and nothing returns to the executor. A command that ended well and proved
  nothing, also one that passes without the work, is taken for done only with a written reason
  (`checks_proved_nothing`), and the mark goes on saying what it stands over. A `contract` check
  that could not run asks none: that is Shadows' own lack, and in a project with no language
  server it would ask at every task.
- **The commit checked may not be the commit reported.** The project's folder may hold later
  commits by the time it is quiet. The confirmation and each row say `same` or `another`, and a
  return names the commit the checks ran at (2026-12-25).
- **Done without confirmed checks needs a reason.** The rule reads the task's latest running
  or committed attempt. While the executor runs, a done mark without a reason answers
  `checks_not_confirmed`. For a committed attempt, the rule still applies after its scope is
  released: a done mark needs a reason if a check did not pass or has no finished result yet.
  With neither, an agent's mark needs a reason (`nothing_committed`); the person may mark their own
  work without one (2026-12-25).
  The reason is recorded and shown with the mark. The Planner still judges (§5.1).
- **A done mark says who made it and over what** (2026-12-25): the person, the Planner, an external
  agent, Shadows (a divided task it closed) or an earlier version it was carried from; and whether
  its checks passed, partly proved it, proved nothing, did not pass, had not ended, or there was
  none, or no commit. A mark from before this reads `unknown`, never the person.
- **The wait is visible, and the refusal says which it is** (Mohammed, 2026-12-07, from the Rasid
  run of 2026-12-06: three tasks ran together, the planner read each commit as it landed, and
  `task_done` answered "checks did not pass" for checks that had not run yet). An attempt's checks
  read with their **confirmation**: `none` (no check is due), `waiting` (for whom: another task's
  executor turn, another task's check holding the lock, named by its task, or a project
  recheck), `running`,
  `passed`, `not_passed`, or, when nothing failed but not everything was proved, `partly_proved`
  or `proved_nothing` (2026-12-25; before it both read `passed`), and the HEAD the finished checks ran at when they all ran at one HEAD. A check's
  start reaches the project stream as its finish does. Who it waits for is live state
  Runs holds in memory, never written; after a restart a confirmation recovery has not reached
  yet reads `waiting` with no one named. The task's run carries the same confirmation, so whatever
  reads a task's progress sees it. A done mark without a reason, over checks
  that ended badly or not at all, is refused in one of two ways: `checks_not_confirmed` when no check failed but some have no result yet (it names them and says
  to wait for the report), and `checks_not_passed` when a finished check did not pass (it names
  them and the HEAD they ran at). The quiet-project rule does not change.
- **A restart loses nothing.** A committed attempt whose checks did not all finish runs them again
  at startup; one whose results are complete but whose notice was not sent sends it. A project
  recheck a restart cut short runs its unfinished checks at startup, keeps the finished ones, then
  ends and tells as it would have (found in `testing8`: a restart left them `not_run` and nothing
  ran them again; `docs/backend/stages.md` at `e7b9332`). A notice is written once, before it is first sent, and a resend is that same
  notice, so it is never sent twice, even when the Planner's settings changed in between.
- **A recheck that fails still ends.** When a recheck's worker stops on an error while the
  daemon runs (a result it cannot save, a folder it cannot read), its unfinished rows become
  `not_run` with the error as their output and the batch finishes with no notice, so the plan
  page and a watcher stop waiting; the person rechecks again. Only when that write also fails does
  the batch wait for startup recovery (`docs/backend/stages.md` at `e7b9332`, from the 2026-11-25 backend review).
- **A done mark frees only the attempt it judged.** The mark records the attempt it judged; the
  same mark sent again finishes freeing that attempt and never frees a later one.
- **A project recheck reruns the checks of the project's done tasks** (Mohammed, 2026-11-16:
  project-wide, each failure reported once). Every done task of every plan and version in the
  project brings its judged attempt's checks. A failing check is told to the Planner of the plan
  that caused the recheck once, with its plan's title and version; it is told again only after it
  has passed in a later recheck. Every check still runs and is recorded. Done marks stand, and a
  done task whose check did not pass in the project's newest finished recheck is served beside its
  mark as one that **no longer holds**, until a recheck passes or it is marked again (2026-12-25).
  A command that several tasks share (same program, arguments, folder and timeout) runs once per
  batch while HEAD stands; its passed or failed result is recorded on every row that names it
  (Mohammed, 2026-12-21: the Nabd recheck ran `go vet ./...` 8 times and tripped the project's
  own rate limit; [evidence](../../evidence/2026-12-21-nabd-live-run.md), items 48 and 58).
- **A project recheck runs when a plan is complete, or when asked** (Mohammed, 2026-11-23,
  replacing "after every done mark"). A done mark runs only its own task's checks. The recheck runs
  once when the mark completes its plan (every task done), and whenever the person or the Planner
  asks for one. Why: in `testing8` each recheck held the project's check lock for 6 to 8 minutes
  over 14 done tasks, and the next ended attempt's own checks and notice waited behind it: the
  last task's notice reached the Planner 5 minutes after its commit
  ([evidence](../../evidence/2026-11-23-testing8-go-python-live.md)). A failure is told as
  above. A recheck that was asked for and in which every check passed tells its asker so in one
  short notice, since nothing else would answer it; the one a completing mark began says nothing
  when nothing new fails (2026-11-24). A batch always finishes: when no Planner can be told (none,
  or one whose thread has no turn yet), a pass or a failure is told to no one and the failing
  rows stay on the plan page for the person to read (2026-11-24: a person-asked batch with a
  failing check otherwise stayed "Rechecking…" until a restart). The person reads a batch (Mohammed, 2026-11-24): its rows
  in order (task, then check), each with its command, outcome, times and stored output; and, while
  it runs, its output live: each row's start, the text its check prints, its finish with the
  outcome, and the batch's end. A watcher who connects mid-row first gets that row's output so
  far. The live output is held in memory by Runs, capped as the stored output is (64 KiB, the
  end kept); it is not journaled and nothing new is written to the database; a restart loses
  only the running row's live output, and the row runs again. A batch's start and end reach the
  project stream (Mohammed, 2026-11-24): `RecheckStarted { project_id, workflow_id, recheck_id }`
  in the write that begins it (a completing mark's or an ask's; `workflow_id` is the cause plan)
  and `RecheckFinished`, same payload, in the write that sets its `finished_at`, also for a batch
  recovery runs again; a replayed ask journals nothing. The plan page reads the last recheck
  again on either, and polls never.
- **The lock orders Shadows' own runs only.** What executors run is ordered by their instructions
  and by waiting on a lock error, as above.
- **An addition is a new attempt,** with its own commit and its own checks.

Trial on `testing4`, 2026-11-15, two tasks together: both executors ran `go test ./...` and
`go vet ./...` at once with no lock error; the first one's run compiled the other's uncommitted
files, which is why Shadows confirms only on a quiet project. Each attempt was `committed` for
about 9 seconds while its turn still ran (report at 21:51:18, turn end 21:51:27 UTC). Both tasks
were done 50 seconds after Start, so waiting for a quiet project costs little.

## 6. Running together in one folder (D2, D3)

**Changed on this branch, 2026-12-25; Mohammed has not reviewed it.** A task's agent works in a
folder and branch of its own, and only a task the person permits works in the project's folder.
[Work modes](../../elon-ux/work-modes-design.md) owns that decision; this section and §7 describe
the project's folder, and what §7 asks of a commit is asked on the work's branch as well.

- A task is **ready** when its plan version is Frozen, its `needs` links are complete, and no
  running task's `writes` intersects its own. Intersection is decided on the glob patterns,
  conservatively: when Shadows cannot prove two patterns disjoint, they intersect.
- Ready tasks may run together. Mohammed starts each one; nothing starts on its own in the
  first release, except the retries in §5.
- `task_ready` selects a compatible group of never-started tasks. For a failed or stopped
  attempt, the Planner reads `task_start_status` for the named task before explaining whether
  a person-requested retry can start. The tool gives the same readiness and refusal as the
  task page. It reserves no scope. Start checks again when the Planner acts.
- **Each executor commits its own files** with `git commit`, on the folder's current branch, and
  reports that commit to Shadows, which checks it and records it (§7, amended 2026-11-09).
  Disjoint writes separate file ownership, but the Git index is shared. The 2026-11-14
  revision uses native `--only` with exact literal paths (§7) to exclude other staged
  changes; Shadows writes no commit and keeps no custom index or commit queue.
- Shared build directories, ports and test databases are not isolated by write scopes.
  The Planner assigns shared-check ownership/order in task instructions; isolated checks
  may run together, while shared project builds/tests are coordinated serially. An
  uncoordinated check is reported as not run, never passed. Slice 4 supplies instruction
  coordination; enforced verification slots remain in slice 5.
- A test failing because of another running or unstarted task's code is reported as pending
  on that task (D4). The critic does not count it as a failure of this task.

## 7. The write boundary

**Amended 2026-11-08 by Mohammed, after the probe**
(evidence `docs/evidence/2026-11-08-executor-write-boundary-probe.md` at `4031168f`). The executor is
built as the Planner is: it has only the tools and permissions its task gives it.

- **Its permissions are its task.** The session gets a fixed tool list and Claude Code
  permission rules built from the task, passed in the session's options: `Read`, `Grep`, `Glob`
  and `TodoWrite` anywhere; `Edit`, `Write` and `MultiEdit` on each `writes` pattern; `Bash`
  for everything (tests, git, generators, containers). What these rules allow runs with no
  question. Any other request reaches Shadows and is refused, as a Planner session's are
  (`PermissionPolicy::Refuse`), and the refusal is a thread entry. The session runs in mode
  `default`, set explicitly: in `auto` and `acceptEdits` no request reaches Shadows at all.
- Shell commands are not policed. A command may still write outside `writes`; the check on the
  reported commit handles that.

**The mode and the file: amended 2026-11-11 by Mohammed, after the first run of a task with a
contract.** Evidence: in two attempts of two, the executor wrote through the shell, which
dropped the backslashes of PHP namespaces, and the `Edit` or `Write` it then asked for on a
path inside `writes` was refused; neither attempt committed. The attempts that committed
before had never called `Edit` or `Write`. This replaces the first bullet above:

- **The executor runs in `auto`.** Nothing it does is asked about and nothing is refused
  while it works. The shell could already write anywhere, so the permission rules guarded
  nothing the commit check does not; they are gone.
- **The reported commit is the one write boundary.** `task_report` refuses a commit that
  changes a path outside `writes`, as before. It also refuses one while `writes` still hold
  uncommitted changes (`dirty_scope`, the same read Start makes):
  what an attempt leaves inside its task's paths is either committed or removed,
  so the next Start is not refused for it. A person's edit inside a running task's `writes`
  blocks its report the same way until it is committed or removed (accepted, Mohammed,
  2026-11-12).
- **The executor is one file.** Its instructions and its tool list live in
  `crates/core-harness/src/executor.md`: the front matter names the tools, the body is the
  instructions. It is compiled in; a project does not change it. The instructions tell the
  executor to change files with its file tools, never through the shell, and never to use
  Python.
- Containers and other processes a task starts keep running after its turn and after Stop;
  stopping them is the project's business, not the attempt's.

**The commit: amended 2026-11-09 by Mohammed, after the first browser run.** Evidence: the
executor ran `python` (a Windows store stub), which installed a Python runtime into
`backend/Python/`; `task_commit` then committed 2354 files, everything changed inside `writes`.
The agent removed the runtime and ran `git commit --amend` from its shell, which dropped the
`Shadows-Attempt` trailer and left Shadows pointing at an orphaned commit. The rule now: the
agent knows what it did, so **the agent makes its own commit and then reports to Shadows
exactly what it did; Shadows checks and records.** This replaces `task_commit`, its temporary
index, its commit queue and its trailer.

- **The executor commits.** It removes its strays first, stages only its own files inside
  `writes`, by exact name, never a binary or an installer. Amended 2026-11-14: stage new
  paths first, then run `git --literal-pathspecs commit --only -m "<message>" -- <own exact paths>`
  on the checked-out branch. Include both rename ends and deleted paths, not a broad
  writes glob or `.`. Other staged/worktree changes, the person's included, stay intact.
  Native Git lock contention retries only the same command, at most three times after
  1/2/4 seconds; never delete another operation's lock. A permission denial when creating
  a lock or writing Git metadata uses the harness's configured approval for the exact Git
  command if offered. If the executor cannot commit, its final message names the failed
  Git step, the obstruction, and the approval outcome if known. Runs' existing failure
  notice carries that message to the Planner.
  The instruction change and real-Git procedure tests belong to slice 4's B-148 (`docs/backend/stages.md` at `d73bb646`).
- **It reports.** It calls `task_report { commit, report, checks, not_verified }`: the commit's
  SHA, an honest account of what it did, what it ran or tested, and what passed or failed, and the
  list of what it did not verify, which it must give even when it is empty (2026-12-25,
  [plan](../../elon-ux/plan.md) H1). The executor's instructions and its first prompt say this
  plainly.
- **Runs checks the reported commit** and refuses, with a reason the agent can act on, when the
  name is not a SHA of a commit in the repository; the commit is not reachable from HEAD; it
  was already reachable from the HEAD recorded when the attempt started; any path it changes
  against its first parent lies outside `writes` (all listed); or it adds or modifies a file
  git counts as binary (all listed). A refusal leaves the attempt `Running`, so the agent fixes
  its commit and reports again.
- **Every commit since the start is read, not only the reported one** (2026-12-25). In the shared
  folder the person and other attempts commit in between, so a commit that no other task reported
  is named to the judge with its paths outside `writes`, and refuses nothing. In a folder that is
  only the attempt's own it will be refused. The tests that stood before and that the work changed
  or removed are named apart: a fact for the judge, not a refusal.
- **On acceptance** the attempt becomes `Committed` with the SHA and the report text, which
  the Report tab shows. One accepted report per attempt; another is `AlreadyCommitted`.
- **Accepted:** a hand edit inside a running task's `writes` enters the commit only if the
  executor stages it. Two tasks never share `writes` (§6), so no task's commit passes the check
  with another's files.

## 8. What the executor and critic receive (D11, D12)

**Executor session**

- Instructions: Shadows' built-in executor instructions (stay in `writes`; build nothing you do
  not own; no mocks for another task's code; a test pending on another task is expected; stop
  and report if the plan is wrong; commit your own files with git, then report the commit).
- The task: goal, reads, writes, acceptance, phases, and for each link the other task's number,
  title, state and label.
- The project structure: the approved map's parts and their folders.
- Tools over Shadows MCP, with a grant scoped to this task: `code_lsp`
  (the project's language servers); `task_report` (the commit the executor made and its account of the work,
  §7). Reporting a problem with evidence and the tasks it affects joins it with the ladder.
- Model: the one chosen on the task page.

**Critic session**

- Instructions: Shadows' built-in critic instructions (read only; review this commit against
  this task; mark each acceptance item with its evidence).
- The task as above, the attempt's commit and its diff, and the executor's report. Not the
  executor's conversation (§19.3).
- Tools: the code index and running the task's checks; `task_review` (the §17.4 outcome and one
  mark per acceptance item: met, not met, or pending on task N).
- Read only: its file-edit tools are refused.

**The Planner on a failure.** The plan's own conversation (`Plans::owner_thread`, planner context
slice 4, brought forward from the manager slice) receives a message naming the task, attempt,
critic findings and evidence. It answers through tools: `task_retry` (with its instruction, into
the executor's session), `task_stop` (with its reason for Mohammed), or a plan Draft. It may read
the code and the diff to investigate.

## 9. Ownership

A new service, **Runs** (`core-runs`), owns attempts: their records, the ready rule, the
concurrency check, the check of a reported commit, the attempt ladder and the critic dispatch. It is listed
in `AppCore` with its contract. This is the controller's proposal and needs Mohammed's approval
with this spec; CLAUDE.md requires a new owner to be a controller decision.

| Owner | Gains |
|---|---|
| `core-runs` (new) | attempts, the ready rule, concurrency, reported commits, ladder, critic dispatch, task status |
| `core-plans` | the suggested model on `TaskContent`; acceptance marks per attempt are read from Runs, the plan stays immutable |
| `core-harness` | executor and critic sessions: their instructions, their scoped grant, their mode |
| `core-grants` | a task-scoped grant |
| `core-threads` / `core-turns` | the Planner's failure message in the plan's owner thread |
| `shadows-mcp` | the task tools of §8 |
| `shadows-http` | start, stop, read attempts, the task page's data |
| web | the task page; the plan page's real progress |

Task status and acceptance marks belong to an attempt, not to the frozen plan, so the two
waiting shared requests are answered by Runs: a task's status is its latest attempt's state;
an item's mark is its latest review's mark. Marks do not carry over to a new plan version.

## 10. Order of building

Each slice runs end to end in the browser before the next.

0. **Probe:** done 2026-11-08; §7 holds its outcome.
1. **One task, by hand:** Runs, the task page (Details, Run), Start/Stop, the executor session
   with its scoped grant and its task's permission rules, `task_report` with its check of the
   executor's own commit (§7, amended 2026-11-09), the Diff tab. No critic: the attempt ends at
   its commit and Mohammed reads it. The `writes` overlap check ships here, so two tasks started
   together are already safe.
2. **The critic:** dispatch after the commit, `task_review`, acceptance marks, the Report tab,
   real plan progress (the two shared requests). Its plan decides whether a task carries
   `checks` (commands) that Runs runs at Start, before the first write, and again after the
   commit, judging each by the earlier project's baseline rule (`shadow-verify/src/baseline.rs`
   in `E:\Globalprojects\shadow`: pass, regression, pre-existing, fixed). A check failing before
   and after is a candidate for "pending on another task" (D4) on evidence, not on the critic's
   word. A baseline at the base commit is not used: it needs a second checkout, which D3 rules out.
3. **The ladder:** the owner thread, the Planner's failure message and its three tools,
   attempts 2 and 3 in the same session, the stop for Mohammed.
4. **Together:** pending-on-another-task marks, and the acceptance run of several tasks at once
   (the overlap check already shipped in slice 1).

## 11. Acceptance

- Mohammed starts T1 of the Laravel plan in the browser; it commits only under `backend/`; the
  Diff tab shows it; the critic marks its three acceptance items.
- A change outside `writes` is left uncommitted and named in the Report.
- A forced critic failure reaches the Planner, which retries in the same session; a second
  failure leads to an investigation and a directed third attempt; a third failure stops and
  shows Mohammed the reason.
- Two tasks with disjoint `writes` run together and produce two separate commits; two with
  intersecting `writes` cannot both start.
- A test waiting on an unstarted task is marked pending on it, not failed.
- A daemon restart mid-attempt neither loses the attempt nor starts it twice.

## 12. Controller's calls

Settled by the controller after the builder check of 2026-11-08. Mohammed reviews them with
this spec; each is marked as the controller's, not his.

1. **Sessions are Threads.** An executor or critic session is a Thread of a new kind (`executor`,
   `critic`), owned by Threads and opened by Harness like the Planner's. The Run tab reuses the
   conversation's entries and events. Runs holds the attempt's thread ids.
2. **Git belongs to Runs**, run through `shadows-process`; no new owner. Start refuses when the
   project folder is not a git repository, or when it already has uncommitted changes inside the
   task's `writes`. Changes elsewhere in the folder are other tasks' business and do not block.
   Commits go to whatever branch the folder has checked out; Shadows never switches it.
3. **Restart.** A running attempt found on startup becomes `Interrupted`: with no accepted
   report Shadows recorded no commit, and git is not searched (amended 2026-11-09, §7). Its
   process is gone. Before notices or checks, a background pass keeps the scope until it has
   saved the leftovers (§5), finished cleaning any durable copy, or undone an incomplete return.
   An absent folder releases the scope. Recovery preserves edits made since the copy. An attempt whose session fails
   to open, or whose turn ends without an accepted report, is `Failed` with that reason. Each attempt is bound to its turn's operation. It does not count toward the cap
   and does not climb the ladder. The Report tab shows it; Start begins a new attempt in a new
   session. Runs reconciles this on startup through Operations.
4. **The ladder lives in Runs, not in prompts.** After a critic FAIL, Runs posts the failure into
   the plan's owner thread and starts a Planner turn with no person present, on the thread's
   remembered model. If that thread is busy, the message waits for the turn to end. Runs refuses
   a fourth attempt without Mohammed's Start, and refuses a third whose `task_retry` carries no
   instruction text.
5. **"Complete" for a `needs` link** is a critic PASS. In slice 1, before the critic exists,
   Mohammed marks a task done by hand on its page. A PASS with items pending on another task is
   complete for its dependants. When the blocking task passes, Runs dispatches the critic again
   for the pending items only; their marks then close.
6. **The executor choice** is the CLI, model and effort saved on a task. The Planner picks
   the smallest model and lowest effort it judges capable from the CLI catalog. Mohammed
   can edit the choice on the newest version. A copied task inherits it and a replacement
   starts empty. Start requires a choice and records it on the attempt.

**When the plan is wrong (Mohammed, 2026-11-08; amended 2026-11-14).** The Planner edits only
the tasks the problem touches. A correction is still a new version, preserving history and
normal approval. A contract problem stops its own attempt and notifies the Planner; other
attempts continue. The Planner assesses which tasks are affected and explicitly stops those
attempts. Creating the corrective Draft does not itself stop every attempt of the plan.
Unaffected running attempts retain their original Frozen contract and are judged against it;
their attempts and done marks are not automatically transferred to the replacement version.
A newer Draft still blocks new Starts on the old version, and work on the corrected version
requires its normal approval. The proposed slice 4 operations are described in
[task questions and parallel work](2026-11-14-task-questions-design.md), approved 2026-11-14.
This ruling replaces the earlier automatic whole-plan stop.

## 13. Documents this changed on approval

- `docs/core/vision.md` §4 (model choice: the person, with the Planner's suggestion) and §6
  (concurrency from the first release, in one folder).
- `docs/core/roadmap.md` Stage 4 (concurrent tasks, no manager) and Stage 8 (what remains: worktrees).
- §17.1 and §17.4 (overlapping-folder and serial-first exclusions), pointing here.
- The messaging spec §8 (slice 2's reports go to the Planner, not the person).
- The planner context spec §6 slice 4 (built with this spec's slice 3).
- `docs/core/future.md` (Executors row, Critic row).
