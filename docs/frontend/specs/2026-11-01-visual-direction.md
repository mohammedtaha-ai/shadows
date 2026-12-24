# Visual direction

The web client takes the look of a desktop coding workspace: near-black greys, flat surfaces,
a quiet sidebar and a new session as its first screen (directed by Rashad, 2026-12-24). It
replaces the palette, radius, type and surface effects of the Google AI Studio design
(approved by Mohammed; `docs/frontend/plans/2026-11-02-ai-studio-ui-migration.md` at
`a7b4009c`), whose screens for plans, design, tasks and settings stay.

The app is laid out as a complete environment: the sidebar, the page under one top bar, and a side
panel beside it on every project page ([code map](../codebase/README.md#the-shell)). The sidebar is
the only list of places, so no rail of parts stands beside it. Every existing page and Core
behavior stays reachable: the day's dashboard is a page of its own at `/today`, and `/` is a new
session. The look makes
controls, selected items, section headings and real operation states easy to tell apart.
Light mode keeps the same hierarchy. Color never replaces the text or icon of an operation
state.

## Look

- Palette: greys for the page, the sidebar, the raised message box and the selected row, with
  one violet accent for focus and progress, as tokens for both themes in `web/src/index.css`.
  The warning tokens stay. A tint the palette lacks becomes one token, defined in both
  themes; no colour is written in a component.
- Radius: `--radius` (`.625rem`).
- Type: the system's Segoe UI for Arabic and Latin text, with the bundled Geist and Plus
  Jakarta Sans where it is missing, and JetBrains Mono for code. Only a greeting uses the
  display serif.
- Surfaces: flat. A step of grey and a hairline separate them; no glow, shadow or gradient
  marks a selected item or a bar.
- Start screen: a new session opens on a greeting over still stars, with the message box
  672 px wide a fixed share down the page. The box does not move while the projects, the CLI
  or the models load. The stars can be hidden, and the choice is kept per browser.
- Sidebar: 270 px wide. A bar with the workspace menu, history and the workspace switch; the
  main destinations; the pinned conversations; a group per project or agent; and the person's
  menu at the foot. A reference app's row appears only where this app has the function itself.
- Hidden sidebar: the button that brings it back is the first thing in the top bar, so no page
  makes room for it.
- Side panel: project tools (the map, files, changes, terminal, environment) open beside the page
  and mirror in Arabic; code, paths and terminal output stay left to right. Where the window is too
  narrow for both, the panel covers the page, which stays alive under it.
- Narrow windows: under 768 px the sidebar is a temporary overlay. Under 640 px the settings
  sections stand over their content and a page's header actions wrap; neither changes a wider
  window. Arabic mirrors every layout.
- After ten seconds of waiting, show a polite “Still waiting…” near the pending action.
  Keep existing content during refresh. Offer Retry for safe reads and check uncertain changes first.
- Motion: bounded. A live activity indicator repeats only while its activity is true; nothing else
  animates continuously. Reduced motion is respected.
- Identity: NYLRA, a four-piece violet-to-pink leaf, as static inline SVG (40 px on the edge
  of a new session's message box, 33 px in a transcript row, 16 px in the header, 14 px in the sidebar). Its stops are
  the `--nylra-*` tokens in both themes. The mark is decorative: text names every state.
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
