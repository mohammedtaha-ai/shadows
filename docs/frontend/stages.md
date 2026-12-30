# Frontend stages

Where frontend work is now. Masada keeps this file; builders read their task
here and set its status. Task shape: [`AGENTS.md`](./AGENTS.md#a-task-in-stagesmd).

## Now

### F-196 · An assistant line is drawn once (open)

- Status: open. Investigated on 2026-12-21, not reproduced. Its findings and task are in the [L2 plan](../backend/plans/2026-12-21-l2-waiting-for-you.md#f-196--an-assistant-line-is-drawn-once-f23-f29), which stays for it.

### F-211 · The Usage page says how much, when and by whom

- Status: done. Design approved by Mohammed on 2026-12-30 from a mockup of his own figures; this text is the design.
- Where: `web/src/app/settings/sections/usage.tsx`, `usage-tables.tsx` (replaced), `usage-period.ts`, `web/src/api/usage.ts`, the `settings` texts in the three locales.
- First regenerate the client: `npm run gen:api`.
- From top to bottom, in the existing panels, tokens and accent colours:
  1. The heading with the period as three buttons in a row (7 days, 30 days, This month), the chosen one filled and `aria-pressed`. No drop-down.
  2. Four small cards: **Tokens** (all of them; under it how many were written by the model), **Turns** (under it how many used no tokens, only when there are any), **Read from cache** (its share of all input; under it "of input, cheaper"), **Estimated cost** ("≈ $0.44"; under it "from list prices"). A cost the provider reported whole is **Cost**, without "≈". With unpriced turns the line under it says how many are not in it. Without any price the card shows "–" and says that the price is not known.
  3. **Tokens per day**: thin bars, one for each day, an empty day as a hairline. The value stands over the bar when there are at most 7 days; every bar tells its day and value on hover and by keyboard. With 30 days only some days are labelled. Plain elements, no chart library.
  4. **By assistant**: one row for each: its name, then in quiet text its model and provider ("3 models" when there are more, which opens to one line for each), its tokens at the end, and one bar in three parts, each with a legend: from cache, new input (`tokens_in` and `cache_write` together), written. Bars are drawn against the assistant with the most tokens. Under it its turns and its cost. An assistant without tokens says "N turns, no tokens reported" and has no bar.
- Large numbers are short (251.6K) in the person's language, with the exact number on hover. An assistant's name comes from the agents the web already reads; a deleted one shows its slug.
- Send the browser's zone as `time_zone`. A period of 7 or 30 days begins at local midnight, today included, so its bars are whole days.
- A quiet line at the bottom: the page counts the AYLUL assistants; projects and the voice of a live call are not in it.
- Loading, the error with Retry and an empty period stay as clear as today.
- Look at it with stand-in data shaped as B-343's answer, in English and Arabic, dark and light, at the dialog's width and narrow: the approved figures (`claude`, Anthropic, claude-opus-5-6: 6 turns, 42 in, 178,547 read, 70,242 written, 2,775 out, about 0.4425 USD, all on 29 December; `shadows`, provider "m", two MiniMax models: 4 turns without tokens), then 30 busy days with four assistants, then an empty period.

### F-215 · A sent page mark is a card, not a wall of text

- Status: done. Asked for by Mohammed on 2026-12-30.
- Plan: [page marks](plans/2026-12-30-page-marks.md#f-215--a-sent-mark-is-a-card-not-a-wall-of-text). It is the whole design: files, reader, layout, texts, tests and what to look at.
- Start at: `web/src/app/page-marks/`, `web/src/app/conversation/entry.tsx`
- Needs: none
- Done when: a message with marks shows the person's words, then a card with the page, its picture and each comment; the agent's text is behind Details; an old message and a waiting one read the same way.

### F-216 · The agent hears a mark's source line and where the component is used

- Status: done. After F-215, by the same builder.
- Plan: [page marks](plans/2026-12-30-page-marks.md#f-216--the-agent-hears-the-line-and-the-place-of-use)
- Start at: `web/src/desktop/browser.ts`, `web/src/app/page-marks/describe.ts`
- Needs: N-26 (`docs/aylul/native/stages.md`)
- Done when: the message names both places and the card's Details shows them.

### F-207 through F-210 · A usage limit, the compaction size and the Planner's cost in the web (L1)

[Approved plan](../backend/plans/2026-12-23-l1-wake-the-planner-less.md), "Web" (Mohammed, 2026-12-23). Each task's section
there is its full text, and its **Files** are its Touch list, with their `contract.yaml` and code-map rows. They start
after B-330 to B-337 (`docs/backend/stages.md`), whose served types they read, and are built in this order:

- F-207 · The conversation waits for the limit, and Continue. Status: blocked (backend). It first regenerates
  `web/src/api/schema.d.ts` (`npm run gen:api`) and `transport/deadlines.generated.ts` (`node scripts/request-deadlines.mjs`).
- F-208 · The task and the plan wait for the limit. Status: blocked (backend)
- F-210 · Choose when to compact, in the Context panel and by `/autocompact`. Status: blocked (backend)
- F-209 · Tell the Planner now, and what it cost. Status: blocked (backend)

### Project roles and independent design

[Approved plan](plans/2026-12-12-project-agent-roles.md) · follow its file scopes and focused tests.

PR #87 (`e94efa9`) is on `main`: L2's web half, "Waiting for you" showing who proposed each item and linking to it (F-195), mockup labels with one revision (F-197), the mockup preview filling its pane (F-198), and the designer's model chosen in its conversation (F-199). Their entries are in the Shipped table; F-196 stays open above. PR #86 (`a8b8610`) is on `main`: the Nabd live run's web fixes, F-193 and F-194, and the designer's empty conversation (S4); their entries are in the Shipped table. PR #83 (`ec9a1dbe`) is on `main`: native extensions (F1 to F9), the project roles (F1 to F5 and F3a), the resizable conversation dock (F-168 to F-171) and the designers' settings (F-172). PR #82 (`2bdb2c81`) is on `main`: the Rasid run's Run tab, checks panel and spent line (F-165 to F-167). Their tasks are in the Shipped table; F-173 to F-175 stay open. PR #85 (`1e566ff`) is on `main`: the web packets of the performance plan (F-183 to F-192), the NYLRA activity motion (F-177 to F-182), and a tool call's row that opens to its command and result (F-176). Their tasks are in the Shipped table; F-173 to F-175 stay open, and the NYLRA and jump-to-latest acceptances are in Known and left.
PR #81 (`4345a65d`) is on `main`: the "Waiting for you" queue (F-158 to F-164). The page lists each proposal and
decision that waits for the person, with Accept, Skip and Decline; the sidebar counts them; the design pages link to
the queue; an approval made through an external connection names it; declined and answered items show what became
of them. Its entries are in this file at `4345a65d`.
PR #80 (`ec50f66f`) is on `main`: external agents like the Planner in the web (F-153 to F-157): Settings gives each
connection its Stop hooks, external vision, map and roadmap proposals are approved on their own page, and the task page
says when an external agent chose the executor or waits for its result. Their entries are in this file at `ec50f66f`.
PR #78 (`261c1abe`) is on `main`: the delivery links on Roadmap, Map, State and the plan graph (F-150 to F-152), and
named external connections with an editable project scope (F-149). PR #77 (`3b17985f`) is on `main`: the Planner's
project switches (F-145 to F-148). PR #76 (`e7b9332`): the project recheck on the plan page (F-137, F-138) and the
screens that follow the stream instead of polling (F-139 to F-144). The project's state view, its ER diagram and screen
flow, and `code_where` in the web (F-130 to F-136) are on `main` in PR #75 (`4d69977d`).

Every task's checks run from `web/`: the tests it names, then `npm run typecheck` and `npm run lint`.

### F-173 through F-175 · Linked conversations, previews and task references

- [Tasks 2–4](plans/2026-12-10-ui-ux-mockups.md) implemented in `a77873d4`, `ec2b5338`, `fe5b0aac`.
- Pending browser acceptance of the full design journey with both crossed provider pairs.

### Shipped

A shipped task's entry, and its plan once deleted, are in this file in Git at the commit named.

| PR | Work | Tasks | Entries at |
|---|---|---|---|
| #40 | The settings dialog | F-2 to F-12, F-14, F-15 | `1a2b601` |
| #41 | Architecture restructuring, web side | F-1, F-23 to F-25 | `c7e7bac4` |
| #43 | W-1 to W-8 | F-16, F-17, F-26, F-27, F-29 to F-32 | `ca618f89` |
| #44 | W-9, W-10, W-12, W-13 | F-20, F-21, F-33 to F-44 | `4d5c022d` |
| #45 | The context ring shows the summary only | F-22 | `29ddfd88` |
| #46 | Each settings form saves only what changed | F-28 | `e95b79c3` |
| #47 | W-11, with B-14 to B-18 | F-45 to F-49 | `4f23c717` |
| #48 | Web polish | F-50 to F-61 | `ce31036d` |
| #49 | AYLUL agents and panel, and the AI Studio UI migration | F-62 to F-76, F-77 (accepted 2026-11-03) | `b40e077b`, `a7b4009c` |
| #51 | The agent form starts empty; the background tasks panel | F-78, F-79 | `16da6b8c` |
| #52, #53 | Per-tool permissions in the agent form | F-80 | `9c7c7e5a` |
| #54 | Agent groups in the main window | F-81 to F-85 | `9e5b9ab2` |
| #57 | Planner context, the inspection view | F-86 to F-89 | `1b413fc4` |
| #60, #61 | Structure and depth, slices 2 to 5 (tried in the browser 2026-11-07) | F-90 to F-95 | `b64242a7`, `a4f89386` |
| #62 to #64 | Conversation order, Codex, the task page | F-96, F-97, F-98 | `3a443ea0`, `217d7540`, `c71b263d` |
| #65 | Task page review, the Diff tab, the Planner's notices | F-106 to F-113 | `617d806f` |
| #67 | Conversation images, the question card, Settings › Code | F-114 to F-116 | `db760593` |
| #68 | Attempt briefs and contract conflicts on the task page and in the Planner's notices | F-102, F-117 to F-120 (skeleton loading and task-page follow-ups) | `d73bb646` |
| #69 | Checks on the task's Report tab, the done reason under its title, and replies in the conversation | F-103 | `4031168f` |
| #70 | Interrupted and stopped attempt cards, the recheck card, decisions with Accept and in the attempt brief (shared request `docs/shared/requests/2026-11-16-slice-6-stop-control.md` at `e78e07dc`) | F-121 to F-124 | `449d4f95` |
| #71 | Executor choice on a task and in a new conversation | F-125 | `0e281585` |
| #72 | Settings › Code as one collapsible row, the plan page's real progress (its read is in `docs/backend/stages.md` at `753b26a4`), the visual acceptances recorded | F-126 to F-128 | `753b26a4` |
| #73 | The Report tab shows the `contract` check as Shadows' own (F-129; plan `docs/backend/plans/2026-11-19-code-record.md` at `7b7abec`) | F-129 | `7b7abec` |
| #75 | The project's state view, its ER diagram and screen flow, pinned elements in plan review and in the attempt brief, `code_where` and its contract inputs and return (the shared requests `docs/shared/requests/2026-11-19-project-state-and-diagrams.md` and `docs/shared/requests/2026-11-19-code-where.md`) | F-130 to F-136 | `4d69977d` |
| #76 | The project recheck on the plan page and its live terminal panel; the screens follow the project stream instead of polling (B-208 to B-210 in `docs/backend/stages.md` at `e7b9332`) | F-137 to F-144 | `e7b9332` |
| #77 | The Planner's project switches: the agent form's switch shared, the project's switch calls, the section "What the Planner may use", and a library change reaching the switches (plan `docs/frontend/plans/2026-11-25-planner-project-switches.md` at `3b17985f`; shared request `docs/shared/requests/2026-11-25-planner-project-switches.md`) | F-145 to F-148 | `3b17985f` |
| #78 | External connections: names and editable project scope (F-149; plan `docs/backend/plans/2026-11-26-external-connection-management.md` at `261c1abe`); related tasks on Roadmap, Map and State, approval requirements and return links, and real dependency status on the plan graph (F-150 to F-152; plan `docs/frontend/plans/2026-11-26-delivery-traceability.md` at `261c1abe`) | F-149 to F-152 | `261c1abe` |
| #80 | External agents like the Planner: Settings → External agents gives each connection its Stop hooks to copy (F-153, F-157); external vision, map and roadmap proposals approved on their own page (F-154); the task page says an executor was chosen by an external agent (F-155) and when its result waits for its author (F-156); the shared request `docs/shared/requests/2026-11-28-external-agents-like-the-planner.md` | F-153 to F-157 | `ec50f66f` |
| #81 | The "Waiting for you" queue: the web reads what waits for the person (F-158); an approval through a connection names it (F-159); the page with Accept, Skip and Decline (F-160); the sidebar's count and dot (F-161); the design pages link to the queue in place of their external sections (F-162); declined proposals and decisions (F-163); answered items with their approver (F-164); plan `docs/frontend/plans/2026-12-05-waiting-for-you.md` at `4345a65d` | F-158 to F-164 | `4345a65d` |
| #82 | The Rasid run's Run tab draws the executor as the conversation does, the checks panel says what the confirmation waits for, and each attempt's spend and the plan total (plan `docs/frontend/plans/2026-12-07-improvements.md` at `2bdb2c81`) | F-165 to F-167 | `2bdb2c81` |
| #83 | Native extensions: project settings by agent, the Extensions page and both markets, native changes, access per role, the Claude catalog in publisher sections and plugins (F1 to F9; plan `docs/frontend/plans/2026-12-13-native-extensions.md` at `ec9a1dbe`); the project role picker and designer icons (F1 to F5 and F3a; plan `docs/frontend/plans/2026-12-12-project-agent-roles.md`, joint acceptance open); the resizable conversation dock (F-168 to F-171; plan `docs/frontend/plans/2026-12-10-resizable-conversation-side-panel.md`, browser acceptance open); the designers' settings (F-172) | F1 to F9 (native), F1 to F5 and F3a, F-168 to F-172 | `ec9a1dbe` |
| #85 | Performance, the web packets: request deadlines and visible slow requests (F-183, F-184), one multiplexed connection per tab and per browser through a shared worker (F-185, F-192), the page transport and the race-safe transcript cache (F-186, F-187), measured blocks that keep the reading position (F-188), the return to live output (F-189), the baseline comparison and recovery proof (F-190), the web reads the versions (F-191); NYLRA activity motion: the static mark, seven poses, the activity projection, the Chat Mode, Agent Mode and header states, the sidebar mirror and the Studio preview (F-177 to F-182); tool calls as rows that open to their command and result (F-176). Plans: `docs/frontend/plans/2026-12-16-performance.md` and `docs/frontend/plans/2026-12-18-one-stream-per-browser.md` at `1e566ff`; the NYLRA plan stays on `main` (Known and left) | F-176 to F-192 | `1e566ff` |
| #86 | The Nabd live run's web fixes: Decline beside Approve on the Planner's vision, map and roadmap cards and beside Accept on its decision card (F-193); the plan page's outcome blocker opens an outcome picker (F-194); an empty designer conversation names the designer (S4). Plan `docs/backend/plans/2026-12-21-live-run-fixes.md` (the full text of its §1 and §2 is in Git at `6830196`) | F-193, F-194; S4 (small fix) | `a8b8610` |
| #87 | L2, everything waiting on the person in one place: "Waiting for you" shows who proposed each item and links to it (F-195); mockup labels say one revision (F-197); the mockup preview fills its pane (F-198; its live check is open); the designer's model is chosen in its conversation (F-199). Plan `docs/backend/plans/2026-12-21-l2-waiting-for-you.md` (kept for F-196) | F-195, F-197 to F-199 | `e94efa9` |
| #88 | L4's web half: Stop asks first and says what happens to the files, and a clash waits for the person (F-200); the task page's Run tab lists the attempt's files (F-201). Plan `docs/backend/plans/2026-12-21-l4-save-a-stopped-attempt.md` at `7c3ad7c6` (its backend half is in `docs/backend/stages.md`) | F-200, F-201 | `7c3ad7c6` |

Dropped without being built: F-99 and F-101 (covered by F-102's brief panel and F-116's server list; the rest is in [future](../core/future.md)), F-100 (with B-102), F-104 and F-105 (with the repair plan; slice 6 replanned them as F-121 to F-124). Their entries and plan are at `d997393a`.

PRs #59 and #66 have no `F-` task. Two composer fixes in PR #61 have none either: `1b85b6e6`
(the textarea grows to 192px) and `e6e6e9cf` (`dir="auto"`, so Arabic runs right to left).

### Known and left

- The light palette and F-114's composer tiles are recorded in `docs/evidence/2026-11-18-visual-acceptance.md`.
  Left to Mohammed: the tiles inside a sent message and the desktop login item (start with Windows).
- Native extensions (PR #83, `ec9a1dbe`): F7's live CLI acceptance and F9's live visual acceptance are with Mohammed. The fixture and layout evidence is in `docs/evidence/2026-12-14-extensions-web.md`.
- Project roles: the preview API lacks the saved task evidence before delivery; Core exposes it on the destination card. The joint real-provider journey stays open (`docs/frontend/plans/2026-12-12-project-agent-roles.md#joint-acceptance`).
- Resizable dock: the browser acceptance in `docs/frontend/plans/2026-12-10-resizable-conversation-side-panel.md#browser-acceptance` is not yet run.
- Rasid run: F-165's tool cards and F-167's Report line are checked live during B-290 (`docs/backend/stages.md`).
- NYLRA activity motion (F-177 to F-182, PR #85 at `1e566ff`): the manual acceptance in `docs/frontend/plans/2026-12-16-nylra-activity-motion.md` ("Manual acceptance and evidence") is not recorded: the seven states at 1.25×, the permission prompt's hourglass, and the long-stream profile. The plan stays until it is.
- Jump to the latest reply (F-189, PR #85 at `1e566ff`): the manual acceptance in `docs/frontend/plans/2026-12-16-jump-to-latest.md` (390 px and 1030 px, RTL, the dock, a hash link) is not recorded. The plan stays until it is.
- Performance (PR #85, `1e566ff`): the real `shadows serve` acceptance with a real provider and the installed desktop WebView fallback were not run (`docs/evidence/2026-12-16-performance-results.md`).
- Live-run fixes (`docs/backend/plans/2026-12-21-live-run-fixes.md` §3; decided by Mohammed on 2026-12-21): L2 is built in PR #87 (`e94efa9`); L4 is built in PR #88 (`7c3ad7c6`); L1 is approved and not built (F-207 to F-210, in Now). L3 is backend and not built; it needs its own approved plan before it enters this file.
- L2's live checks were not run (PR #87, `e94efa9`): the 1440×900 state-bar check of F-198 with B-320 (`docs/backend/stages.md`, Known and left). F-196 (an assistant line drawn twice) is open, in Now.
- L4 on Rasid, 2026-12-23 (PR #88, `7c3ad7c6`): the Run tab names an attempt's paths twice, in "Allowed writes" and in the list below it; Start on a done task asks nothing (`docs/backend/stages.md`, Known and left). No task yet.

### Before a new task

Its shared request must be accepted and its backend response must exist. Expand the API hooks,
routing, event refresh, contracts and code-map paths first. The old mockup's `Built` label is not
evidence of completion.
