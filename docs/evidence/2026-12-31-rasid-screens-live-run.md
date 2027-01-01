# Rasid screens live run: findings (2026-12-31)

A live run of Shadows on a real project, Rasid (Go, PostgreSQL 18, React): one plan of a script
fix and five approved screens, versions 2 to 4, seven tasks done. Shadows on `claude/shadows-computer`
(`0a94cfc9`), Windows 11, the installed desktop build of that day. A Claude session acted as the
person through Shadows' HTTP API. Planner: Codex, then Claude Code (Opus 5.6 medium) when Codex
reached its usage limit. Executors: Claude Code, Sonnet 5.6 medium.

These are dated facts, not decisions. Each finding says how far it was checked:
**proven** (reproduced, or read in the data or the code), **seen** (observed, cause not looked for),
**reported** (the Planner said so). Times are UTC.

## Fixed since, in code

Written on `claude/rasid-findings` on 2026-12-31. Built, and the tests of the changed parts passed, on
2027-01-01; **not tried in the running app yet**: 1, 3, 4, 5 (as warnings to the Planner, not blockers), 6, 7, 8 (said on the
plan's page, where it is approved), 13, 14, 15, 17 and 18. For 16, executors in a plan's folder were
also told that the search reads another folder; that line is gone, and the use is to be measured again.
Not here: 2, 10 and 11 belong to the usage-limit plan (B-330 to B-337). The live output of a running
background command is not shown yet.

## Findings

1. [Notices] **When another Planner takes over a plan, it never hears that a task ended.** Proven.
   A notice goes to the conversation that wrote the plan version (`plan.written_by` in
   `crates/core-runs/src/notify.rs`), not to the one that started the attempt. Codex was at its limit,
   a Claude Planner was opened on the plan (`StartTurn.plan`) and started T3; T3's notice went to the
   Codex conversation at 15:09:59 and the Claude Planner stayed idle until it was told by hand. The
   rest of the run needed each notice passed on by a script.
   Idea: send it to the conversation that started the attempt, or let a conversation that continues a
   plan become its recipient.
2. [Limits] **A plan was approved and nobody started it, because the Planner was at its limit.** Seen.
   The message was accepted (202); its turn failed one second later with the limit's text and reset
   time. Nothing offered to go on with another provider. B-330 to B-337 cover part of this.
3. [Plan folder] **The plan's own folder starts without the project's ignored `.env`.** Proven. Rasid's
   `dev.ps1` then generated a new database password there, and the database check failed on login
   (`28P01`) against the running container. Copying the project's `.env` fixed it.
   Idea: name the ignored files a plan folder needs, in the project's environment settings.
4. [Repair] **An automatic repair started for a failure no code could fix.** Seen. The login failure
   above started T1's attempts 3 and 5; attempt 5 changed nothing. While attempt 3 ran, Shadows
   declined the Planner's own correction (reported).
5. [Plan checks] **A plan with no blockers stopped twice on its own contract.** Proven. T2 told the
   executor to read five mockups and pinned none, so `task_mockup_file` refused them. T3 replaced a
   screen and left two tests that describe the old one outside its writes. Each cost a new version.
   Idea: a blocker when a task's text names a mockup it does not pin, and a warning when a file that
   refers to a changed file is in neither its reads nor its writes.
6. [Branches] **Renaming the project's main branch leaves an open plan on the old name.** Proven.
   `master` became `main`; the plan's branch still answers `base: "master"`, and a merge looks that
   branch up by name (`crates/core-runs/src/finish.rs`, "The branch … is gone."). No route changes it.
7. [Branches] **One follow-up task holds the whole plan's merge.** Proven. T8 was added for later, and
   the branch page answers "1 of its 7 task(s) are not done". The branch was merged on GitHub instead (rasid#1).
8. [Branches] **Finishing a plan pushes it and opens a pull request by default.** Proven
   (`ProjectBranching` default in `crates/core-runs/src/model_branch.rs`). The person had not asked for
   a push; the Planner noticed it and said so.
   Idea: say it on the approval card, where the person decides.
9. [Questions] **Not a fault: a question answered in a message is closed.** Two `person_question` rows
   keep `chosen` empty, but `open_questions` counts a later message of the person as the answer, and
   `/waiting` listed neither.
10. [Limits] **A message queued behind a turn that hit the usage limit stayed in the queue.** Seen. The
    turn failed, and the queued message still waited after the daemon was restarted on another
    account. It went out only after a new message was sent by hand and its turn completed.
11. [Accounts] **Changing the Claude account in the middle of a conversation costs its thinking.** Seen.
    The restarted conversation went on, with Claude's warning that thinking written under another
    organization cannot be used. The warning appears as an ordinary reply of the Planner.
12. [Marks] **The last task of a plan could not be marked done: `STORAGE_UNAVAILABLE`.** Proven and
    fixed in the commit that adds this line. Finishing a plan reads the saved brief of every done
    task of the project. `LayoutPart.holds` came on 2026-12-24 (`5d0aec59`) without a default, so 34 of
    Rasid's 45 briefs no longer opened. All 45 open with the fix. The answer blamed the database,
    which was healthy, so the Planner could not find the cause.
13. [Recheck] **The project recheck runs old checks in the finished plan's folder, and one of them
    recreated the project's database container.** Proven. The folder had no `.env` (finding 3), so
    `dev.ps1` wrote a new password and Compose recreated `rasid-db-1` with it. The volume and all data
    stayed, and 11 of 45 rechecks failed on the login. Nobody had asked for a recheck: marking the
    plan's one task done started it.
    Idea: give plan folders the ignored files they need before any check runs there, and say on the
    plan's page that finishing it runs the project's older checks.
14. [Executors] **Long commands never go to the background, and with today's code it would not be safe.**
    Proven for the first half, read in the code for the second. In the deployment plan's first five
    executor sessions no command used `run_in_background`; long checks ran in the foreground with a
    10-minute timeout, up to 6 min 39 s. If one did go to the background and the turn ended, `observe`
    in `crates/core-runs/src/watch.rs` settles the attempt as "ended without a commit" when the turn
    ends, without asking whether the session still has background tasks (`Tasks::running` knows).
    The screen shows only "Ran 1 tool" and a clock meanwhile, so a working check looks stuck.
    Raised by Mohammed. Idea: do not settle an attempt while its session has a running background
    task, then tell executors to run long checks there, and show the command's latest output.
15. [Branches] **A plan merged on GitHub outside Shadows still asks to be merged.** Proven. Both
    branches were in `main` (rasid#1 and rasid#2), yet the Changes panel kept "Ready for you … merge it
    into main" for one and "In progress" for the other. The same answer counts 0 commits and 0 files
    left to merge, so Shadows has the fact and does not use it.
    Idea: when the branch holds nothing that its base lacks, say "Already in main" and offer to close.
16. [Code tools] **The index and the language servers work, and almost nobody asks them.** Proven.
    gopls and the TypeScript server were running and answered live (definitions confirmed, uses
    listed), and the index was ready with 152 files. In 18 executor sessions of the day's three plans
    `code_where` was called once, `code_outline` and `code_lsp` never, though `executor.md` says to ask
    them first and every session loaded them. The two Planner conversations never called them. All
    searched with grep instead.
17. [Code tools] **In a plan's own folder, two of the three tools answer about another copy of the code.**
    Read in the code. `code_outline` reads the plan's folder; `code_where` (`record_tools.rs`) and
    `code_lsp` (`code_tools.rs`) ask by project, so they answer for the project's main folder. The index
    had no `RequireUnprivilegedLogin`, which T2 had committed on the plan's branch an hour before. An
    executor would be told a new symbol does not exist, or be given old line numbers.
18. [Code tools] **`code_where` took 9 to 20 s for "SignUp"**, and 0.1 to 2.2 s for four other questions.
    Seen. The live half may take 20 s and 30 asks. The index alone answered in under 0.1 s.
    Idea for 16 to 18, in this order: make both tools read the plan's folder, answer from the index at
    once and ask the server only for uses, then measure again whether executors use them.
19. [Checks] **A question that waited for the executor made a finished check run again.** Proven. The
    Planner asked T8's executor a question while it worked. The executor's turn ended at 20:07:07, its
    check began, and the question's turn ran from 20:07:11 to 20:07:23. It changed nothing, but a turn
    that overlaps a check voids it, so the whole check ran again from 20:10:54 to 20:14:19. The Planner
    saw the new start time and could not say why.
    Fixed and tested, not tried in the running app yet: a waiting question begins before the check does. Its test
    is `a_question_that_waited_goes_before_the_check`. Not done: telling the Planner why a check starts again.
20. [Executors] **T8's executor stopped to read an outside program's source, four times over.** Proven,
    raised by Mohammed. It needed to know how Debian's `sstpc` checks certificates. No Shadows tool
    could answer: they know the project's files only. The contract did not say it, and each of four
    commands started a new container and downloaded the source again. What it found changed the design
    (`sstpc` does not check the host name), so the question was a good one, asked too late.
    Across T3 to T8 the executors made 160 tool calls, 65 with a search command in them, and none to a
    code_ tool.
    Written in the guides, not built yet: the Planner settles such facts while planning and pins them in
    the contract; an executor fetches a source once. An index of outside libraries is not built.
21. [Conversation] **An executor's first message was shown twice while it worked.** Proven by a test. A
    short message can be saved before the page hears of its streamed text; the page then took the
    streamed copy for a new message. Fixed in `web/src/app/conversation/reply.ts`.
22. [Checks] **A task that wrote a guide ran 33 minutes of other tasks' checks.** Proven, raised by Mohammed.
    T10 changed two READMEs and one check script. Its own check took 6 and 11 s. Shadows also ran the
    checks of T5, T7, T8 and T9, 15 and 18 minutes, because the contract names an output of each, and the
    second time only the guide's text had changed. In the whole plan, T3 to T10, checks took 82
    minutes, 59 of them earlier tasks' checks. The rule is in `specs_in`
    (`crates/core-runs/src/store/checks.rs`): it looks at what the task uses, never at what its commit changed.
    Planned as part 5 of [one living plan](../backend/plans/2027-01-01-one-living-plan.md).

## What worked

- Executors stopped on a wrong contract instead of inventing a design or editing outside their files.
- The Planner's own reviews found faults that the checks had passed: stale reads in the router script,
  and a certificate that removal could have deleted by name.
- Stopping an attempt left no files behind, and changing its model before the restart worked.
- A message sent into a running turn (`send-now`) reached the Planner before it signed the task off.

## The fixes and step 1, tried on Rasid (2027-01-01, 19:44 to 19:51 UTC)

- T10, a guide: its own check ran for 4 s and six checks of earlier tasks were left out. The attempt before it
  spent more than 18 minutes on them. The Planner was told which, and marked the task done in 33 s.
- `code_where AuthService.SignIn` gave its code, what it does and the task that described it in one answer. Who
  uses it did not fit the 3 s: gopls needs about 1.3 s each time a file is opened. Fixed: the function asked for
  is asked about first. Not done: a file's other functions still open it again for each question.
- A check Shadows could not run, as it was closing, went back to the executor as a failure. Fixed: Shadows runs
  it again after a restart.
- **Open:** when a background command ends, Claude Code goes on by itself. That work, its words and tokens are in
  no turn of Shadows: attempt 3 reported and ended without them. The adapter tells such work apart and gives its
  tokens (`autonomousCycleEnd`), which Shadows does not read yet.
- A stack check cut off by closing the app left 11 containers, 5 images and 4 volumes in Docker. Removed by hand.
