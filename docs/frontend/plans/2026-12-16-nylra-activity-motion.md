# NYLRA Activity Motion Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give Shadows a static NYLRA workspace mark, seven truthful activity poses, and a floating way back to the streaming reply, with a development preview linked from Companion Studio.

**Architecture:** Keep SVG artwork, timing and the visual vocabulary in the shared web UI. The open conversation projects existing facts into one visual state and shares it with its own surfaces and the corresponding sidebar row. The development preview imports the same renderer through web Vite, while AYLUL Studio links out without loading web source.

**Tech Stack:** Existing React ^19.2.8, TypeScript ~6.0.2, SVG, CSS, motion/react ^13.4.2, lucide-react ^1.47.0, TanStack React Query ^5.103.2, Vite ^8.3.0, Vitest ^5.0.1, happy-dom ^20.14.5 and desktop @playwright/test 1.64.1.

**Spec:** [Visual direction](../specs/2026-11-01-visual-direction.md), [themes](../specs/2026-11-16-themes-design.md), [motion reference](mockups/2026-12-16-nylra-states.html) and the user requirements recorded below. Draft for Mohammed's review. Baseline `feature/ui-polish-and-fixes` at `4f6434f6`. No stage assignments until approval.

## Global Constraints

- “Motion: bounded; no continuous decorative animation. Reduced motion is respected.”
- “Color never replaces the text or icon of an operation state.”
- “Keep the disclosure arrow, CLI and activity state separate.”
- Production defaults are 1.25× and a 33 CSS px square in the transcript. The workspace mark never moves.
- No new dependencies, package scripts, fonts, network services, schema edits, database changes or persisted preferences. Use the existing theme tokens in `web/src/index.css` for both themes. Any additional brand stops belong there.
- No direct imports across workspaces. No sidebar import of conversation internals. No second SSE subscription, polling, manually built API URL or copied Core status reducer.
- Preserve Queue, Stop, permission answers, focus, dock, hash navigation, transcript ordering, durable handoff and read-only views. Keep contracts and the hand-maintained frontend code map in each affected commit.

## Review Focus

1. A paused or reduced-motion user can recognize the pen, hourglass and result without seeing a frame advance (T2).
2. A previous operation's tool, permission or trailing reply cannot override the current operation on reconnect (T3).
3. A long reply, delayed image or shrinking viewport during a smooth jump cannot strand the reader or fight a new upward gesture (T5).
4. Switching quickly between a planner and linked designer cannot leave activity on the wrong role or replay an old success (T4, T6).
5. Starting only one dev server, or shipping either production bundle, cannot introduce a dependency on the other workspace's Studio (T7).

---

## Design inputs and proposed decisions

Open `docs/frontend/plans/mockups/2026-12-16-nylra-states.html` in a browser. Select each Arabic tab independently, click speed once from 1× to 1.25×, scrub and compare at 33 px and enlarged. Original path on this machine:

```text
C:/Users/Mohammed/.codex/visualizations/2026/12/15/01a27bb9-a26f-7ff0-a12f-9cf827b7a600/nylra-states.html
```

The snapshot is a reference only. Keep the four-piece silhouette, orbit, pen tip following the ink and independent controls. Its timer drives simulated data, its size toggle scales an entire stage, and its paths approximate the original. Production uses a real 33 px component, explicit activity inputs and final artwork matched to the PNG. Never import the HTML, sample plan, global IDs, synthetic progress or inline script into the application.

| Root file at planning time | Purpose |
|---|---|
| `35271c2e-8226-4878-947f-038b94d919ff-no-bg.png` | NYLRA transparent shape and rightward lean |
| `nylra-icon.jpg` | Check violet-to-pink contrast on white |
| `9ca07b12-7544-4c92-9130-7ed4cb33a213-no-bg.png` | Separate AYLUL reference |
| `aylul-icon.jpg` | AYLUL white-background reference |

All four are untracked at baseline. Keep them intact. T1 uses the two NYLRA references from this checkout, records the normalized paths in tracked source, and makes later tasks independent of local originals. Preserve the AYLUL workspace's current mark. No global brand rename, app icon replacement or second identity switcher.

### Playback contract

| Key | Full-size behavior | Reference seconds → seconds at 1.25× |
|---|---|---|
| thinking | Rotate the four leaves once, fan out with orbital light and reunite. | 4 → 3.2 |
| tool | Turn into code brackets and slash, stagger their motion, return. | 6 → 4.8 |
| writing | Assemble the fountain pen at 43°, move its tip along the glowing stroke, return. | 9.8 → 7.84 |
| waiting | Resolve into a gold hourglass, breathe gently while waiting. | 7 → 5.6 |
| completed | Form a check with a brief highlight, settle. | 5.5 → 4.4 |
| error | Form an exclamation with a short red shake, settle. | 5 → 4 |
| idle | Show the intact NYLRA mark. | static |

Proposed production differences for review: active states repeat only while visible and applicable. Completed and error play once for a newly observed running → terminal transition, hold the recognizable result through the end of the interval, then remove the transcript animation. Retain the textual result in the header. Idle appears as a static mark without adding a permanent transcript row. The Studio can loop every non-idle state including the return to the leaf. The preview's writing lines never enter conversation history.

### Ownership and file map

Paths below use `W = web/src`, `A = web/src/app`, `C = web/src/app/conversation`, `S = web/src/app/sidebar`, `D = apps/desktop`. Expand these literally. All task paths are relative to the repository root.

| Owner | Files and responsibility |
|---|---|
| Shared web presentation | `A/activity-mark.tsx` inline SVG, `A/activity-geometry.ts` normalized paths, `A/activity-motion.ts` deterministic sampling, `A/activity-presence.tsx` mounted conversation presentation bridge |
| Web composition | `A/shell.tsx` provider above sidebar and outlet, `W/index.css` theme and focus styles |
| Conversation | `C/activity-visual.ts` fact projection, `C/use-activity-visual.ts` live inputs and terminal lifetime, `C/conversation.tsx` wiring, `C/messages.tsx` tail and viewport, `C/status-badge.tsx` compact icon, `C/agent-board.tsx` board status, `C/permission-card.tsx` live match reuse |
| Follow behavior | `C/use-message-follow.ts` sole pin owner, `C/jump-to-latest.tsx` accessible action |
| Sidebar | `S/workspace-switcher.tsx` fixed symbol, `S/thread-list.tsx` separate activity slot |
| Development | `web/activity-studio.html`, `web/activity-studio.tsx` standalone Vite entry, `D/studio.html` local link, desktop tests and README |
| Documentation | `docs/frontend/codebase/README.md` (MAP), `docs/frontend/specs/2026-11-01-visual-direction.md` (LOOK), `C/contract.yaml`, `S/contract.yaml`, `D/src/features/companion/studio/contract.yaml` |

The previous suggestion of a generic components folder is superseded by the existing shared module used by `A/role-icon.tsx`. List shared source and test files in MAP's shared module membership, public import targets only in its entry list, plus one job row per mapped file. Keep geometry internal to shared. Use the existing conversation and sidebar globs. Never weaken architecture tests.

### Working convention

For each task run its RED command under `web/` unless stated. A test failure must match the missing behavior. Re-run it GREEN, then run `npm run typecheck`, `npm run lint`, `npm run build`, `npx vitest run src/codemap.test.ts src/architecture`. All exit 0. For each commit from root, stage each listed created, modified and test path explicitly with `git add -- <paths>`, inspect `git diff --cached --stat`, then use the task's commit command. Include MAP for every new mapped file. No blanket staging. For T1 and T2 keep the correct workspace static even when activity is supplied elsewhere. The regression assertions below use Vitest, the project's happy-dom setup and local fixtures specified in each task.

### Task 1: Static NYLRA artwork in the workspace menu

**Files:** Create `A/activity-geometry.ts`, `A/activity-mark.tsx`. Modify `S/workspace-switcher.tsx`, `S/contract.yaml`, `W/index.css`, MAP, LOOK. Test `S/sidebar.test.tsx`.

**Interfaces:** Consume existing `Workspace` and theme. Export `ActivityMark({state, size = 33}: {state: 'idle'; size?: number}): React.JSX.Element`. Geometry exports `type Piece = readonly [number,number,number,number,number,number,number,number,number,number,number,number,number,number,number,number]` and `leaf: readonly [Piece,Piece,Piece,Piece]` within shared.

- [ ] Write `shows a static NYLRA only in Shadows` in the sidebar fixture. Assert `expect(trigger.querySelector('svg[data-activity="idle"]')?.getAttribute('width')).toBe('20')`, `expect(trigger.querySelector('animate')).toBeNull()`. Switch workspace, assert the NYLRA selector disappears and the menu still works.
- [ ] RED: `npx vitest run src/app/sidebar/sidebar.test.tsx` fails on the missing mark.
- [ ] Normalize the tight alpha bounds to the reference's centered coordinates. Match the white cutouts and two tips with four fitted segments using eight coordinate pairs each. Compare the intact pose against the PNG at 20, 33 and 128 px. Keep colors in NYLRA gradient tokens for light and dark. Use React `useId()` for each defs reference, including glow and ink.
- [ ] Render the idle SVG as decorative inside the existing size-7 tile for `workspace === 'shadows'`. Preserve label, current menu choice and chevrons. Keep LeafMark for AYLUL. Document the identity and sizes in LOOK.
- [ ] GREEN: repeat sidebar test plus the web gates. Verify two simultaneous marks have disjoint defs IDs.
- [ ] Commit `git commit -m "Show the static NYLRA mark in the Shadows workspace menu"`.

### Task 2: Seven deterministic poses and animation

**Files:** Create `A/activity-motion.ts`, `A/activity-motion.test.ts`, `A/activity-mark.test.tsx`. Modify `A/activity-geometry.ts`, `A/activity-mark.tsx`, `W/index.css`, MAP, LOOK.

**Interfaces:** Export via `A/activity-mark.tsx` the union `ActivityState = 'thinking' | 'tool' | 'writing' | 'waiting' | 'completed' | 'error' | 'idle'`, `durationMs(state: ActivityState, speed?: number): number` and `ActivityMark({state,size,speed,progress,mode}: ActivityMarkProps): React.JSX.Element`. Props are `{state: ActivityState; size?: number; speed?: number; progress?: number; mode?: 'live' | 'still' | 'preview'}`. Defaults 33, 1.25, uncontrolled, live. Internal `sampleActivity(state: ActivityState, progress: number, preview: boolean): ActivityFrame` returns four pieces, rotation degrees, separation, opacity of orbit, pen and stroke progress, plus translation in SVG units.

- [ ] Write `samples seven states at the selected rate`: `expect(states.map(s => durationMs(s))).toEqual([3200,4800,7840,5600,4400,4000,0])` using table order. Assert four finite pieces at 0, .25, .5, .75, 1 and identical start/end leaf for looping states. Assert a terminal live frame at 1 stays on its result.
- [ ] Write `keeps a readable mid-pose without ticking`: mock reduced motion, render writing, assert `expect(svg.dataset.activity).toBe('writing')`, `expect(raf).not.toHaveBeenCalled()` on the isolated motion scheduler. Verify idle, still and controlled preview allocate no clock, hidden tab pauses, cleanup cancels the last frame.
- [ ] RED: `npx vitest run src/app/activity-motion.test.ts src/app/activity-mark.test.tsx` fails on missing samples.
- [ ] Port the reference arrays `pen/tool/glass/error/done`, stroke path and piece ordering to geometry. Use cosine interpolation `(1-cos(πp))/2` after clamping. Match reference seconds before speed scaling: thinking starts .35 over 3.2, other entries .32 over 1.55, return starts 1.8 before end over 1.5. Writing follows path from 2.4 to 7.1, lifts by 7.9. Sample stroke length once, offset the pen by its rotated tip. Keep the full pen and its glow inside the viewport. No samples from untrusted HTML at runtime.
- [ ] Use local SVG refs and one cancellable requestAnimationFrame loop per visible live mark. Use motion/react reduced-motion preference, visibilitychange and IntersectionObserver. No per-frame React state in production. Reset only on state or operation identity changes. Controlled progress clamps to [0,1]. For still/reduced use midpoint, idle uses the leaf. Compact sizes ≤20 use the legible still silhouette without dust or blur. Limit bloom to the main mark, reserve stable layout independent of rotation.
- [ ] GREEN: repeat both tests and gates. Check StrictMode remount and two instances with different phases.
- [ ] Commit `git commit -m "Animate NYLRA activity poses with deterministic SVG frames"`.

### Task 3: One activity projection for the open conversation

**Files:** Create `C/activity-visual.ts`, `C/use-activity-visual.ts`, `C/activity-visual.test.ts`. Modify `C/permission-card.tsx`, `C/use-conversation.ts`, `C/contract.yaml`, MAP. Test also `C/permission-card.test.tsx`, `C/use-conversation.test.tsx`.

**Interfaces:** Consume `Turn` from turn-state, `ShownReply` from reply, `liveSteps(frames, entries, op, ended)` from activity-rows, `waitingPermissionsQuery` from api/permissions. Export `matchingPermission(entry: ThreadEntry, waiting: readonly WaitingPermission[]): WaitingPermission | undefined`, `activityOf(facts: ActivityFacts): ActivityState`, `useActivityVisual(threadId: string, c: ReturnType<typeof useConversation>): ActivityVisual`. Facts are `{running: Turn|null; latest: Turn|null; live: boolean; ended: boolean; waiting: boolean; busy: boolean; writing: boolean; thinking: boolean}`. Visual is `{state: ActivityState; operationId: string|null; showTail: boolean}`. Expose `replyOperationId: string|null` from useConversation's existing reply.op alongside shownReply.

- [ ] Write `prioritizes live approval over tool over writing` with active Running facts. Assert `expect(activityOf({...runningFacts, waiting:true, busy:true, writing:true})).toBe('waiting')`, dropping waiting yields tool and dropping busy then yields writing. Cover Pending, stopRequested, live=false, lastTurnEnd, Failed, Interrupted, Cancelled, Completed and no turns.
- [ ] Extend the existing PermissionAsked fixture with another thread, request and operation. Assert `expect(matchingPermission(asked, [{...request,thread_id:'t2'}])).toBeUndefined()`. Verify the live request disappearing through project invalidation clears waiting with no POST from the indicator. Feed a stale frame with a written final card, retained non-live reply, and unrelated operation's frame. Assert no tool or pen.
- [ ] RED: `npx vitest run src/app/conversation/activity-visual.test.ts src/app/conversation/permission-card.test.tsx src/app/conversation/use-conversation.test.tsx` fails on absent projection.
- [ ] Extract the existing permission-card request matcher, reuse it in both callers. Enable the shared query observer only for a relevant PermissionAsked entry, require a successful non-error result, same thread and request, and exclude explicitly mismatched operation IDs. A null operation ID requires exact live thread/request proof. Historical cards, proposals, generic questions and queued messages alone cannot indicate a pending permission. Keep PermissionAnswer solely responsible for answering.
- [ ] Use `c.running.id` and `liveSteps(Object.values(c.stream.tools), c.entries.data ?? [], c.running.id, false)` while running. Only pending/in_progress count. Never select activity by the last frame in the object. Require current replyOperationId, reply.live and nonempty tail for writing. Do not infer writing from a tool title, old cuts, tool completion or the planning panel. A streamed plan paragraph gets the pen.
- [ ] Map no running turn by latest status (Completed → completed, Failed → error, Cancelled/Interrupted/unknown → idle with original badge preserved). While running suppress live claims for stopRequested, non-live transport or matching lastTurnEnd. Otherwise prefer waiting, tool, writing, then c.thinking or Pending → thinking, else idle. Preserve existing labels and reconnect UI.
- [ ] Record the active ID only after caughtUp on a live connection. On matching completion/failure showTail for one durationMs interval, clear on new operation, route change, disconnect or unmount. An initial terminal snapshot gets only the static result. Use fake timers to prove duplicate snapshots cannot restart the interval.
- [ ] GREEN: repeat tests and gates. Confirm no change to turnReducer, reply handoff, permission mutation or stream protocol.
- [ ] Commit `git commit -m "Project current conversation facts into NYLRA activity"`.

### Task 4: Show the same state in Chat Mode, Agent Mode and the header

**Files:** Modify `C/conversation.tsx`, `C/messages.tsx`, `C/agent-board.tsx`, `C/status-badge.tsx`, `C/contract.yaml`, LOOK. Test `C/conversation.test.tsx`, `C/agent-board.test.tsx`.

**Interfaces:** Call T3 once at the open conversation. Pass `activity?: ActivityVisual` into Messages, AgentBoard and StatusBadge. Preserve existing running/latest/thinking inputs for their current callers. The conversation header already accepts a status slot.

- [ ] Use the local startApp fixtures for `shows one live tail through thinking, tools, writing and waiting`. Assert `expect(tail.querySelectorAll('svg[data-activity]')).toHaveLength(1)`, `expect(tail.querySelector('svg')?.getAttribute('width')).toBe('33')`, matching header data-activity, and exact reply text once after durable replacement. Check a pending approval retains its action buttons and warning text.
- [ ] Write `does not celebrate old history`: start with Completed, assert no tail. Observe Running then Completed on the same ID, advance 4400 ms, assert no tail and the Completed badge remains. Repeat failure at 4000 ms. Assert stop, cancellation, interruption and failed stream retain text without a false success. Verify role icon, AgentBoard counts and read-only executor behavior.
- [ ] RED: `npx vitest run src/app/conversation/conversation.test.tsx src/app/conversation/agent-board.test.tsx` fails on missing activity SVG.
- [ ] Replace the waiting pill in the ol with one stable motion.li for showTail. Use the same ID across text deltas, key a fresh animation by operation ID and state. Remove the visible Thinking capsule. Provide a single polite, visually hidden text label for activity changes, never per token. Keep operational labels, tool summaries, todo cards, streamed cursor and approval panel. Keep legacy behavior for read-only consumers without activity.
- [ ] Replace just the generic spinner/dot in StatusBadge with a 16 px still mark when activity is supplied. Preserve look(), text, operational colors and Starting/Stopping/Cancelled/Interrupted semantics. Forward to the board badge. Keep the Agent Execution section and its tool counts unchanged. Avoid a second animated tail in the board.
- [ ] GREEN: repeat tests and gates. Verify transitions at 33 px with light/dark themes and no layout shift on each delta.
- [ ] Commit `git commit -m "Show current activity in conversation and board surfaces"`.

### Task 5: Floating return to live output

**Files:** Create `C/use-message-follow.ts`, `C/jump-to-latest.tsx`, `C/use-message-follow.test.tsx`, `C/jump-to-latest.test.tsx`. Modify `C/messages.tsx`, `C/conversation.tsx`, `C/conversation.test.tsx`, `C/contract.yaml`, `W/index.css`, MAP, LOOK.

**Interfaces:** `useMessageFollow(threadId: string, entries: readonly ThreadEntry[] | undefined): {scroller: React.RefObject<HTMLDivElement|null>; content: React.RefObject<HTMLOListElement|null>; detached: boolean; jump: () => void}` owns location hash and all scroll listeners. Pass `threadId?: string` to Messages from Conversation, fall back to location.pathname for other mounted readers. `JumpToLatest({state,onJump}: {state: ActivityState; onJump: () => void}): React.JSX.Element`.

- [ ] Test `uses the existing pin boundary` with a simulated 1000 px scrollHeight and 500 px viewport. Assert at scrollTop 453 `expect(detached()).toBe(false)`, at 452 true. Send deltas and resize while detached, assert scrollTop remains 452. Include no overflow, a hash loaded after entries, and route change.
- [ ] Test `resumes on latest bottom and yields to manual scroll`. Drive animation frames, increase scrollHeight to 1260 mid-jump, assert `expect(el.scrollTop).toBe(760)` after the jump, then follow new deltas. A new upward wheel, touch drag, keyboard scroll or scrollbar drag cancels the jump. Reduced motion reaches 760 immediately. Unmount releases observer, listeners and frame.
- [ ] Test `returns by mouse, keyboard and touch` on a native button. Assert `expect(button.getAttribute('aria-label')).toBe('Jump to latest message')`, single activation, fresh pose while detached, safe arrow after completion, disappearance on pin and no activation on hover. Test opening the dock while detached.
- [ ] RED: `npx vitest run src/app/conversation/use-message-follow.test.tsx src/app/conversation/jump-to-latest.test.tsx src/app/conversation/conversation.test.tsx` fails before the hook and control exist.
- [ ] Move existing pinned, followed and hash effects out of Messages. Keep strict gap <48 pin detection. Use refs for pinned/detached/jumping and publish React state only on a boundary change. Observe the scroller and ol with ResizeObserver for delayed media, composer height and dock reflow. While pinned follow content. While detached retain position and hide only when naturally back at bottom. Honor the existing one-time pathname + hash target first. Reset on thread change.
- [ ] Animate jump for 260 ms with `1-(1-p)^3` easing from the start to the current maximum each frame. Ignore own scroll events while jumping. On finish snap to the latest maximum, re-pin and resume. Cancel on user input, new hash, route change or unmount. No global window scroll or focus theft.
- [ ] Put an absolute button in a relative flex-1 min-h-0 wrapper beside the scroller, centered 12 px above its lower edge, outside the ol. Use a 44 px hit target with a 33 px moving mark. Mouse hover and focus-visible crossfade to Lucide ArrowDown in 140 ms, restore on leave/blur. Coarse pointers get a visible arrow cue and first-tap action. Reduced motion swaps immediately. After activity ends while detached keep an arrow to unread output. Hide when pinned, empty, loading without content, or in a read-only surface. No jump from an unsolicited delta.
- [ ] GREEN: repeat tests and gates. Browser-check the real hover, touch and keyboard paths in T7's acceptance matrix.
- [ ] Commit `git commit -m "Return to the latest reply without disturbing readers"`.

### Task 6: Mirror activity beside the selected sidebar conversation

**Files:** Create `A/activity-presence.tsx`, `A/activity-presence.test.tsx`. Modify `A/shell.tsx`, `C/conversation.tsx`, `S/thread-list.tsx`, `C/contract.yaml`, `S/contract.yaml`, MAP, LOOK. Test `S/sidebar.test.tsx`.

**Interfaces:** Shared exports `ActivityPresenceProvider({children}: {children: React.ReactNode})`, `usePublishActivity(projectId: string, threadId: string, state: ActivityState): void`, `useRowActivity(projectId: string, threadId: string): ActivityState | null`. Use a scoped context with a stable writer and a separate read value. No Core session state in this bridge.

- [ ] Test `ignores cleanup from the previous publisher`: mount A, publish B, unmount A, assert `expect(row('B')).toBe('writing')`, `expect(row('A')).toBeNull()`. Verify same thread ID in a different project, nested designer, collapsed tree, StrictMode and final cleanup.
- [ ] Test sidebar keeps role label and disclosure while selected activity changes. Assert `expect(activeLink.querySelectorAll('[data-activity]')).toHaveLength(1)` and no indicator on unrelated threads. Assert no extra per-row operation or stream requests.
- [ ] RED: `npx vitest run src/app/activity-presence.test.tsx src/app/sidebar/sidebar.test.tsx` fails before shared provider.
- [ ] Mount provider above Sidebar and Outlet inside Shell. Publish only primitive state and IDs on change, guard cleanup with publisher identity. Read in a small row component inside renderThread, never call hooks in the nested render function. Show a separate 14 px still silhouette beside the selected row for non-idle states. Preserve existing role, ellipsis, CLI and truncation.
- [ ] GREEN: repeat tests and gates. Confirm 100 inactive rows open no extra connections. The list alone has no verified live activity for other sessions. Broader coverage needs a separately approved data source.
- [ ] Commit `git commit -m "Mirror the selected conversation activity in the sidebar"`.

### Task 7: Development motion preview accessible from Companion Studio

**Files:** Create `web/activity-studio.html`, `web/activity-studio.tsx`, `web/activity-studio.test.tsx`. Modify `web/tsconfig.app.json`, `D/studio.html`, `D/tests/companion/studio.spec.ts`, `D/tests/companion/production.test.ts`, `D/src/features/companion/studio/contract.yaml`, `D/README.md`, `web/README.md`. Keep `D/src/features/companion/studio/CompanionStudio.tsx` and both production entry graphs untouched.

**Interfaces:** `ActivityStudio(): React.JSX.Element` consumes T2's renderer, state type and duration function. Mount only under `import.meta.env.DEV` at a dedicated root. Development link contract is `http://127.0.0.1:5184/activity-studio.html`. This is a proposed new local preview endpoint served by Vite, not a Core API or production route.

- [ ] Write `plays a selected state without auto-advancing` with happy-dom, createRoot, act and a mocked clock. Assert `expect(speed.textContent).toBe('1.25×')`, speed cycle `[1.5,2,1,1.25]`, initial thinking, writing still selected after 16 seconds, progress stays constant on pause, replay resets time, seek pauses, exact width 33 in compact view. Keyboard-select all seven poses. Assert no API call.
- [ ] Add desktop Playwright test `character studio offers the local motion preview`. Navigate explicitly to `/studio.html` after existing fixture setup. Assert `await expect(page.getByRole('link',{name:'Activity motion'})).toHaveAttribute('href','http://127.0.0.1:5184/activity-studio.html')`. Keep it local, no second server for this test. Add a production assertion rejecting the preview URL and module in companion output.
- [ ] RED: from web run `npx vitest run activity-studio.test.tsx`. From apps/desktop run `npx playwright test studio.spec.ts -g "local motion preview"`. Expect missing component and link respectively.
- [ ] Extend tsconfig.app include with both root TSX files explicitly. Use a separate Vite HTML input for dev only, outside public and outside normal production inputs. Load web index.css and existing theme classes. Recreate the reference's isolated state tabs, preview stage, demo writing rows, 33 px/enlarged toggle, light/dark toggle, pause, replay, speed and range 0–1000. Use a single controlled preview clock. On speed change preserve progress. Seeking works while paused. Reduced motion starts paused on a meaningful pose. No settings storage.
- [ ] Put an ordinary development-only anchor outside the desktop Studio React root, new tab with noopener noreferrer. Add the web preview start command beside it as local help if the server is absent. Never auto-open or prefetch. Document the two commands below, and keep companion production entries unchanged.
- [ ] GREEN: repeat both tests, web gates and `npm run test:companion:unit`, `npm run test:companion:production`, `npm run test:companion:browser` in apps/desktop. From web run `npm run build -- --mode desktop`. Check normal web dist before desktop build and desktop output afterwards for no activity-studio HTML, controls or preview module in desktop-modules.json. Confirm regular activity-mark is included. Close manual dev servers before Playwright takes its own port.
- [ ] Commit `git commit -m "Preview web activity motion from the development character studio"`.

## Manual acceptance and evidence

After T7 start these in separate terminals from the repo root. The preview server works alone. Existing companion development uses the second command.

```powershell
npm --prefix web run dev -- --host 127.0.0.1 --port 5184 --strictPort
npm --prefix apps/desktop run dev -- --port 5185 --strictPort
```

Open [Character Studio](http://127.0.0.1:5185/studio.html), follow Activity motion, and compare [web preview](http://127.0.0.1:5184/activity-studio.html) with the archived mockup. Then use the project's normal configured `shadows serve` and connected web client for real conversation checks. Keep the following evidence separate from fixture results.

- [ ] Compare all seven states paused at entry, midpoint and exit at 1.25×. Capture both themes at 33 px plus enlarged pen tip and separated leaves. Check the static Shadows menu, existing AYLUL identity and no clipped glow at 100% and 200% zoom.
- [ ] Run a long plan reply in a test project. Scroll up, read through new tokens, hover and leave, click the arrow, repeat using Tab + Enter and touch. Check 390 px and 1030 px widths, RTL text, dock open/closed and composer growth. Switch threads during a jump. Check a hash link still lands on its entry.
- [ ] Use a benign permission prompt on a test conversation. Confirm the hourglass appears only while waiting, answer manually through the original card, and verify state clears. Test disconnection, cancellation, failure and successful completion separately. Never manufacture a real approval or post automatically.
- [ ] Profile a long stream. Verify no per-frame transcript render, zero clocks for static/reduced/hidden marks, no new subscriptions on sidebar expansion and no leaked callbacks after navigation. Review console and daemon logs. Report provider scenarios not exercised as pending.
- [ ] Record tested commit, commands, screenshots, observed states, failures and limitations in the execution report. Run the repository branch gate once before PR per AGENTS.md. Keep generated API files unchanged. No release or merge approval is implied.

## Self-review and approval boundary

T1 owns artwork and static identity. T2 owns seven pose definitions and rate. T3 owns fact precedence. T4 displays them. T5 owns navigation and follow. T6 handles the selected row. T7 supplies the reusable preview and production exclusion checks. All five review risks have named tests. T1 → T2 → T3 → T4 → T5/T6 is the integration order. T7 depends on T2 for development, with final acceptance after T5 and T6.

Approval includes the proposed local Studio link, selected-row scope, small still icons and one-shot results. A persistent settings editor, a live overview of every background session and new AYLUL animation artwork are separate decisions. After approval, assign stage IDs in the owning workspaces, keeping web work and the desktop link under their respective owners. Until then this plan and the archived reference are the only deliverables.
