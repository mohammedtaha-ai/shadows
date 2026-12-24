# Visual direction

The web client takes the look Google AI Studio designed for it: its palette, radius, type,
surfaces and screens (approved by Mohammed; migration in the
plan, `docs/frontend/plans/2026-11-02-ai-studio-ui-migration.md` at `a7b4009c`).

The app is laid out as a complete environment: a rail of its parts, the sidebar of the open part, the page
under one top bar, and a side panel beside it on every project page ([code map](../codebase/README.md#the-shell)).
Core behavior stays authoritative. The look makes
controls, selected items, section headings and real operation states easy to tell apart.
Light mode keeps the same hierarchy. Color never replaces the text or icon of an operation
state.

## Look

- Palette: the design's values for the dark and the light theme, as tokens in
  `web/src/index.css`. The warning tokens stay. A tint the design needs and the palette
  lacks becomes one token, defined in both themes; no colour is written in a component.
- Radius: the design's `--radius` (`.75rem`).
- Type: Plus Jakarta Sans for text and JetBrains Mono for code; Geist (variable) is loaded as the fallback.
- Surfaces: the design's panel, glow, active-pill and grid-backdrop treatments, built on
  the palette tokens so they hold in light mode.
- After ten seconds of waiting, show a polite “Still waiting…” near the pending action.
  Keep existing content during refresh. Offer Retry for safe reads and check uncertain changes first.
- Motion: bounded. A live activity indicator repeats only while its activity is true; nothing else
  animates continuously. Reduced motion is respected.
- Identity: the rail opens with NYLRA, a four-piece violet-to-pink leaf, as static
  inline SVG (24 px in the rail, 33 px in a transcript row, 16 px in the header, 14 px in the
  sidebar). Its stops are the `--nylra-*` tokens in both themes. The mark is decorative: text names every state.
- Poses: thinking, tool, writing, waiting, completed, error and idle, at 1.25x (3.2, 4.8, 7.84,
  5.6, 4.4, 4.0 s). Completed and error play once and hold; the rest repeat only while visible.
  A paused, reduced-motion or 20 px or smaller mark shows a still pose (the middle of the
  interval; a plain silhouette at 20 px or smaller) that is still recognizable.
- Conversation surfaces: one 33 px live tail under the transcript replaces the Thinking pill, and
  the header badge shows a 16 px still mark of the same state. Operational labels, tool rows,
  the approval card and the streamed cursor stay; a result plays once for a turn seen running.
- Sidebar: the selected conversation's row shows a 14 px still mark of its state, beside the role
  icon and apart from the disclosure arrow. Rows of other conversations show none.

## Project role icons

**Planned, 2026-12-12.** Use the [project role](../../core/specs/2026-09-24-harness-controls-design.md#project-conversation-roles)
as the visual identity in the picker, conversation header, cards and sidebar.
Replace the generic message bubble for both root conversations and linked
children. Keep the disclosure arrow, CLI and activity state separate.

Use local SVG artwork with a distinct silhouette and theme token per role.
The starting direction is offset violet diamond layers for Planner and four
rose petals with a central cutout for UI/UX. Keep the same icon across CLIs.
Give every link an accessible role name, including when an Arabic title is
truncated. Use a neutral fallback for unavailable artwork. Verify both themes,
keyboard navigation and the narrow sidebar with identically titled threads.

## Ownership and dependencies

`web/src/index.css` owns palette and effects. Shared UI controls consume those tokens;
features own their existing state and use semantic classes. No new HTTP rule, event
surface or composition root. The companion panel follows its own CSS owner and typed
platform/native boundaries in the accepted agents-and-panel design.

Existing Base UI/shadcn, Tailwind, Motion and Lucide cover the controls. The fonts ship
locally from `@fontsource/plus-jakarta-sans` and `@fontsource/jetbrains-mono` (approved by
Mohammed); no font is loaded from a CDN.

## Planned features

A feature the design shows and Core does not yet serve may show, inside the `Planned`
marker, with no invented value: a dash, an empty bar, a disabled control, never a guess or
a sample. No progress percentage, model state, memory metric or runtime capability is
computed in the client; each one shown is Core's answer or sits empty inside `Planned`.
Each `Planned` block's reason names the shared request in `docs/shared/requests/` it waits
for.
