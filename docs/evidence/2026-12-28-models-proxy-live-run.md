# Models Proxy live run: findings (2026-12-27 → 2026-12-28)

A live run of Shadows on a new, empty project, "models_proxy" (a self-hosted gateway for AI
models, like LiteLLM but simpler): Rust (Axum, SQLx) + PostgreSQL 18 + React/Vite. Shadows on
`claude/shadows-next`, from `976182be` to `eb998a9d`, on Windows 11, `shadows serve --debug` with
the web on Vite. A Claude session acted as the person, in the Claude desktop app's browser pane.
Planner and Designer: Claude Code, Opus 5.6 Medium. Executors: Claude Code, Sonnet 5.6.

Reached when this was written: vision, 5 decisions, 9 tables, 12 flows, 9 mockups, map, roadmap and
a plan of 24 tasks, 6 of them done. The run is not over.

These are dated facts, not decisions. Each finding says how far it was checked:
**proven** (reproduced, or read in the log or the code), **seen** (observed, cause not looked for),
**reported** (the Planner said so). Times are UTC.

## Fixed during the run

1. [Web] **Every conversation stayed on "Reconnecting" on the dev server.** Proven. The shared event
   worker imported `api/transport`, which since `42ce5905` imported `tr` from a `.tsx`. Vite adds
   React's refresh code to a `.tsx`, and it needs a `window`. The worker died at start and told
   nobody. The test that walks the worker's imports had skipped what it could not resolve to a `.ts`.
   Fixed in `dafcdaef`, checked in the pane.
2. [Web] **A tab hidden for more than 30 s stayed on "Reconnecting".** Proven. The worker dropped a
   silent tab and stopped listening on its port, and the tab went on using that port. Hidden tabs are
   silent by design. Fixed in `5cefa1f4` (a Web Lock instead of the timeout). Checked in the pane
   with a page made to look hidden for 45 s, not with a tab the browser really hid.
3. [Web] **Mockups were blank in the Claude desktop app's browser pane.** Proven. The pane drops
   requests to the daemon that start in a sandboxed frame; Chrome 158 shows the same mockup. Fixed in
   `eb998a9d` (the app writes the design's files into the frame). Still true: the frame can stay
   white for more than 10 s on first load, and nothing says that it is loading.

## Open: Shadows

### Language servers
4. [LSP] **A server that fails to start 3 times is never tried again, even after it is installed.**
   Proven. `MAX_FAILED_STARTS = 3` in `crates/codebase/src/watch.rs`. Task 1 pinned Rust 1.99.1, a
   toolchain without rust-analyzer. It failed at 21:51, 21:52 and 21:53, was installed at 22:15, ran
   by hand from the project folder, and still read `failed` at 22:39. Restarting the daemon cleared
   it. By the code, switching the server off and on should clear it too; not tried.
   Idea: try again when the command, the toolchain file or the installed version changes, and offer
   "Try again" beside the error.
5. [LSP] **The error shown is not the cause.** Proven. The state said "info: syncing channel updates
   for 1.99.1-x86_64-pc-windows-msvc", rustup's progress line. The first stderr line is kept, and the
   cause comes later.

### Notices to the Planner
6. [Notices] **Some notices arrive many minutes late.** Proven from the times; cause not looked for.
   The Planner read some late ones after it had already judged the task, and each cost an Opus turn
   that ended in "nothing new".

   | Attempt | Ended | Notice reached the Planner | Late by |
   |---|---|---|---|
   | T2 #2 | 21:55:53 | 22:10:40 | 14 min 47 s |
   | T3 #2 | 22:31:06 | 22:44:01 | 12 min 55 s |
   | T4 #2 | 22:24:31 | 22:36:40 | 12 min 9 s |
   | T3 #1 | 22:21:41 | 22:25:38 | 3 min 57 s |
   | T1 #3 | 22:11:42 | 22:15:06 | 3 min 24 s |

   The notices of T18 #1 and T5 #3 came the next day, after the usage limit and a restart. Until then
   the Planner believed T18's had never been sent.
7. [Checks] **An attempt began by itself although the tests had passed.** Proven that it happened.
   Shadows ran T5's check and recorded `c1 inconclusive (exit 0)`, then started T5 #2 (origin
   `checks`). It changed no code. The Planner had not asked for it and could not say why it had begun.
   To look at: why exit 0 was inconclusive, and whether "inconclusive" should start an attempt.
8. [Checks] A check is skipped when another task has uncommitted files in the folder. Reported, for
   T5 while T6 was unfinished. With 3 or 4 tasks at once in one folder this will be common.
9. [Checks] The Planner ran checks that Shadows had already run. The person had to tell it to read the
   results instead. My own instruction ("run its checks") caused part of this.

### Usage limit
10. [Limits] **Tasks are started into a limit that is already reached.** Proven. T18, T19 and T20
    started between 22:42:27 and 22:42:35, and each failed within 7 to 12 s. The Planner was then
    woken by each failure and failed too. After the reset nothing goes on until the person says so.
    Idea: hold new starts once the limit is hit, show when it resets, and offer to go on then.

### Models and effort
11. [Planner] **The Planner chose Opus for 11 of 24 tasks and high effort for most of the plan.** The
    person wanted a smaller model and medium effort, and found out only after tasks had started. The
    plan's approval page does not show the model or effort of each task. Idea: show them there, with
    one control for the whole plan, and let the project hold a default.

### Planner's conversation
12. [Planner] **Text the person should have read never appeared.** Proven. The Planner asked for a
    reply about "the five failover points", which stood nowhere in the conversation or the design. It
    had also recorded them as decision D3 before they were confirmed; it withdrew D3 when asked.
13. [Planner] The first long answer was given twice, in full and then shortened, around a question
    card.
14. [Planner] After a person stops a task, the Planner is told only that it was stopped. It said that
    the whole build was paused while both tasks were already running again: a new Start tells it
    nothing.
15. [Flow] The map, the roadmap and the plan each need an approval, and each ended a turn. The Planner
    said itself that it should have asked for the first two together.

### Web
16. [Web] An empty tool row, with a check mark and no name, stood under the Planner's answer. Seen once.
17. [Web] The message box keeps its text for about 3 s after Send while a closed session opens again
    (`POST /turns` took 3.2 s), so it looks unsent.
18. [Web] "Accept" moves while cards load above it. Two clicks landed elsewhere because of this.
19. [Web] "Waiting for you" is empty while the 12 technologies and the visual identity wait: the
    Planner lists them as waiting, the page does not. Seen; not looked into.

### Desktop app
20. [Desktop] The app is set to port 4318 with its own database, so it meets the development daemon,
    which holds another one. It was closed before it could be seen what it shows then. The running
    tasks were not disturbed.
21. [Desktop] `apps/desktop/src-tauri/gen/schemas/windows-schema.json` changes on every build: the
    `set_tray_texts` permission was never committed. Still uncommitted.

## What worked well
- Stopping a task, changing its model and starting it again: a new session, uncommitted files put back.
- T6 was cut off by the limit with 7 uncommitted files. They were set aside, and its second attempt
  committed.
- The plan refuses a task that changes a file no earlier task creates, and it found 11 missing links.
- The Planner's reviews found gaps the checks could not: a wrong sign-in route, missing user editing,
  and a check tool that ignored options it did not know.
- An executor stopped with "contract conflict" instead of weakening a page guard to pass an old test.
- The Designer drew 74 pages in Arabic and English. No mockup was sent back.
- TypeScript's server and the file index ran throughout.

## Notes for models_proxy itself
- Out of credit must be recognised by OpenAI's `error.code`, not `error.type` (tasks 7 and 12).
- Sign out does nothing yet on the placeholder pages; tasks 18 to 22 replace them.
- The Anthropic and Google adapters are tested on recorded formats only. A real key must prove them.
- Task 23 (HTTPS) waits for permission to download the Caddy image.
- This machine has `docker-compose`, not `docker compose`. The Setup screen shows the second form.

## The tester's own mistakes
- Clicked by position while the person was using the same tab. One click probably accepted D1. It had
  been read and was the person's choice, but it was not meant.
- Approved the plan without looking at the tasks' models.
- Said that a message was still unsent when it was only slow to leave (finding 17).
