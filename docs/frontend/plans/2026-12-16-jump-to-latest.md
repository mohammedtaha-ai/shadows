# Jump to the Latest Reply Implementation Plan

**Goal:** A floating button above the composer returns a reader who scrolled up to the live end of the conversation, without disturbing a reader who is reading history.

**Origin:** Task 5 of [NYLRA activity motion](2026-12-16-nylra-activity-motion.md), split out on 2026-12-16 because it rewrites the conversation's scroll ownership and is independent of the artwork. Mohammed (2026-12-16): it waits for the performance plan ([2026-12-16-performance.md](2026-12-16-performance.md), 1.3 long conversations), which changes the same scrolling, and is planned with it.

**Status:** Not approved on its own. Its Task 1 is built as P9b (F-189) of `docs/frontend/plans/2026-12-16-performance.md` at `1e566ff`, which reads it; this file holds no task of its own.

**Order:** after the NYLRA plan's Task 4, which also changes `messages.tsx`. Until NYLRA's T2 lands, `JumpToLatest` shows the Lucide `ArrowDown` alone, and the moving mark is added after T2. Paths and the working convention follow the NYLRA plan (`C = web/src/app/conversation`, `W = web/src`, MAP, LOOK).

Manual acceptance: run a long plan reply in a test project. Scroll up, read through new tokens, hover and leave, click the arrow, repeat using Tab + Enter and touch. Check 390 px and 1030 px widths, RTL text, dock open/closed and composer growth. Switch threads during a jump. Check a hash link still lands on its entry.

### Task 1: Floating return to live output

**Files:** Create `C/use-message-follow.ts`, `C/jump-to-latest.tsx`, `C/use-message-follow.test.tsx`, `C/jump-to-latest.test.tsx`. Modify `C/messages.tsx`, `C/conversation.tsx`, `C/conversation.test.tsx`, `C/contract.yaml`, `W/index.css`, MAP, LOOK.

**Interfaces:** `useMessageFollow(threadId: string, entries: readonly ThreadEntry[] | undefined): {scroller: React.RefObject<HTMLDivElement|null>; content: React.RefObject<HTMLOListElement|null>; detached: boolean; jump: () => void}` owns location hash and all scroll listeners. Pass `threadId?: string` to Messages from Conversation, fall back to location.pathname for other mounted readers. `JumpToLatest({state,onJump}: {state: ActivityState; onJump: () => void}): React.JSX.Element`.

- [ ] Test `uses the existing pin boundary` with a simulated 1000 px scrollHeight and 500 px viewport. Assert at scrollTop 453 `expect(detached()).toBe(false)`, at 452 true. Send deltas and resize while detached, assert scrollTop remains 452. Include no overflow, a hash loaded after entries, and route change.
- [ ] Test `resumes on latest bottom and yields to manual scroll`. Drive animation frames, increase scrollHeight to 1260 mid-jump, assert `expect(el.scrollTop).toBe(760)` after the jump, then follow new deltas. A new upward wheel, touch drag, keyboard scroll or scrollbar drag cancels the jump. Reduced motion reaches 760 immediately. Unmount releases observer, listeners and frame.
- [ ] Test `returns by mouse, keyboard and touch` on a native button. Assert `expect(button.getAttribute('aria-label')).toBe('Jump to latest message')`, single activation, fresh pose while detached, safe arrow after completion, disappearance on pin and no activation on hover. Test opening the dock while detached.
- [ ] RED: `npx vitest run src/app/conversation/use-message-follow.test.tsx src/app/conversation/jump-to-latest.test.tsx src/app/conversation/conversation.test.tsx` fails before the hook and control exist.
- [ ] Move existing pinned, followed and hash effects out of Messages. Keep strict gap <48 pin detection. Use refs for pinned/detached/jumping and publish React state only on a boundary change. Observe the scroller and ol with ResizeObserver for delayed media, composer height and dock reflow. While pinned follow content. While detached retain position and hide only when naturally back at bottom. Honor the existing one-time pathname + hash target first. Reset on thread change.
- [ ] Animate jump for 260 ms with `1-(1-p)^3` easing from the start to the current maximum each frame. Ignore own scroll events while jumping. On finish snap to the latest maximum, re-pin and resume. Cancel on user input, new hash, route change or unmount. No global window scroll or focus theft.
- [ ] Put an absolute button in a relative flex-1 min-h-0 wrapper beside the scroller, centered 12 px above its lower edge, outside the ol. Use a 44 px hit target with a 33 px moving mark. Mouse hover and focus-visible crossfade to Lucide ArrowDown in 140 ms, restore on leave/blur. Coarse pointers get a visible arrow cue and first-tap action. Reduced motion swaps immediately. After activity ends while detached keep an arrow to unread output. Hide when pinned, empty, loading without content, or in a read-only surface. No jump from an unsolicited delta.
- [ ] GREEN: repeat tests and gates. Browser-check the real hover, touch and keyboard paths in the manual acceptance above.
- [ ] Commit `git commit -m "Return to the latest reply without disturbing readers"`.
