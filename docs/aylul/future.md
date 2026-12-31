# AYLUL — future list

What AYLUL is meant to do and does not do yet, one line each. It decides nothing and copies
nothing: each line points to the part of [the vision](./vision.md) that says why, and a feature
that gets a design points to its spec. Where the long-form vision names NYLRA, Hermes or a cloud
brain, [the current direction](./vision.md#current-direction-2026-10-19) replaces it: AYLUL's
brain is Claude Code run by Shadows Core, or Shadows' own engine. Shadows' own list is [`../future.md`](../core/future.md).

**Status:** `next` (chosen to start soon) · `planned` (has a spec or a plan) · `idea` (nothing
written beyond the vision). A feature leaves this list when it is delivered.

## Now and next

| Feature | What it gives Mohammed | Status | Why |
|---|---|---|---|
| Auto that reviews | In Auto, ordinary steps run and only what goes beyond his request asks him | next, free to take: [tasks](specs/2026-12-31-computer-plugin-and-auto-review-design.md#tasks) | [using the computer](./vision.md#using-the-computer-2026-12-31) |
| Shadows plugins | Adds a tool to the app from Settings without rebuilding it | next, taken by Mohammed: [tasks](specs/2026-12-31-computer-plugin-and-auto-review-design.md#tasks) | [using the computer](./vision.md#using-the-computer-2026-12-31) |
| Computer control | AYLUL uses his mouse, keyboard and screen quickly, through our own plugin with the character as its face, in the `shadows-plugins` repository | next, taken by Mohammed: [tasks](specs/2026-12-31-computer-plugin-and-auto-review-design.md#tasks) | [using the computer](./vision.md#using-the-computer-2026-12-31) |
| [Embedded desktop browser](#embedded-desktop-browser) | After interactive Mockups, test a running project beside the conversation and compare it with the approved design. | next: the browser panel is built (`web/src/app/browser/`); inspection and agent control are not | [current direction](./vision.md#current-direction-2026-10-19) |
| Work profile | Watches the agents through hooks, explains their work, alerts. Sessions, requests and refusal rules for Claude Code are built ([hook design](native/specs/2026-10-13-aylul-hook-laptop-design.md)); explaining and alerting are not | next | [current direction](./vision.md#current-direction-2026-10-19) |
| Personal profile | Email, YouTube and personal preferences | idea | [current direction](./vision.md#current-direction-2026-10-19) |

### Embedded desktop browser

Preliminary structure discussed on 2026-12-12. Engine choice and permission rules remain open.

1. **Shadows Mockups.** Core owns [saved designs, revisions, approval and task references](../core/specs/2026-10-03-project-planning-workspace-design.md#screen-mockups).
   The shared web client previews the design and its local interactions without requiring Desktop.
2. **AYLUL Desktop.** Use the existing [Tauri shell](native/specs/2026-10-26-desktop-architecture-design.md)
   with a maintained browser engine. Keep the shared Shadows UI alongside a separate Browser panel.
   Give the person tabs, an address bar, back, forward and reload for websites and locally running apps.
   Keep page content isolated from the desktop's native commands.
3. **Inspection.** Switch between phone, tablet and desktop viewport sizes, inspect elements,
   read console messages and capture screenshots. Compare the running app at the same viewport
   with the exact approved Mockup revision pinned to the task.
4. **Agent control.** Later, expose browser actions through permissioned MCP tools. The Planner
   and Designer can review the result, the Executor can exercise the implementation, and the
   Reviewer can send differences back to the Executor. Define which tabs and actions each agent
   may access and how the person can revoke access before enabling automation.

### Voice: where the talk stopped (2026-11-02)

Notes for the voice design when it starts; they decide nothing.

- **What Mohammed wants:** to speak to AYLUL on the desktop as in ChatGPT Live ("open YouTube
  and play …"), and AYLUL to tell him by voice when Claude finishes.
- **No new SDK.** The Claude Agent SDK is already under `harness/claude` (`claude-agent-acp`);
  voice is a layer over the turn's streamed text, not a second brain or entry path.
- **Kept from a ChatGPT proposal:** voice separate from reasoning; tool events are shown, never
  spoken; stopping speech is not stopping the turn; Silero VAD locally with echo cancelling
  (AEC); MiniMax bidirectional streaming TTS (`task_cancel`, `task_flush`) for streamed replies;
  voice cloning or design for AYLUL's own voice; MiniMax's `(laughs)`/`(sighs)` tags.
- **Not taken:** a TypeScript `packages/` layer beside Core; a second "conversation mode" model
  before measuring.
- **Open:** where the MiniMax connection lives (the desktop holds the microphone, Core holds the
  key); the first step is a spike measuring the time from the end of his speech to AYLUL's first
  spoken word through Claude Code and MiniMax.
- **Order:** after the work profile and the personal profile.

## Working with Shadows

| Feature | What it gives Mohammed | Status | Why |
|---|---|---|---|
| Liaison for the Planner | Explains a blocker with its sources, carries his direction back as a proposal | idea | [vision §4](./vision.md#4-the-core-vision), [§11](./vision.md#11-context-engine) |
| Decision Gateway | Approval bound to the exact proposal, confirmed in a trusted surface | idea | [vision §9](./vision.md#9-human-in-the-loop-decision-gateway), [§23](./vision.md#23-approval-integrity) |
| Relay while away | The Planner's question and his answer travel when he is not at the machine | idea | [current direction](./vision.md#current-direction-2026-10-19) |
| Answers with sources | "Why?" shows the plans, contracts and decisions behind a summary; fact vs. inference | idea | [vision §25](./vision.md#25-explainability-and-provenance), [§26](./vision.md#26-trust-and-confidence) |
| Decision replay | "What happens if I choose A?" simulated by the Planner without changing the plan | idea | [vision §42](./vision.md#42-replay-and-decision-simulation), [§43](./vision.md#43-counterfactual-explanations) |
| Shadows tools set up by AYLUL | The main assistant sets up Shadows for him: a language server from a link he pastes, assistants, the Planners' MCP per project | idea (Mohammed, 2026-11-13) | [language servers design](../backend/specs/2026-11-13-language-servers-design.md): a server is added by hand in Settings › Code until then |
| Decision feedback | Compares what a decision expected with what happened | idea | [vision §44](./vision.md#44-decision-quality-feedback) |

## Attention and channels

| Feature | What it gives Mohammed | Status | Why |
|---|---|---|---|
| Notification policy | Severity, quiet hours and impact decide whether to log, notify, speak or call | idea | [vision §16](./vision.md#16-notification-and-escalation-policy) |
| Batching and attention budget | Related events explained together; small decisions grouped | idea | [vision §35](./vision.md#35-smart-notification-batching), [§45](./vision.md#45-attention-budget) |
| Scheduled briefings | Morning and evening summaries, text or voice | idea | [vision §34](./vision.md#34-scheduled-briefings) |
| Remote alerts | Telegram or similar first, then a mobile app with Explain / Approve / Reject | idea | [current direction](./vision.md#current-direction-2026-10-19), [vision §17](./vision.md#17-mobile-experience) |
| Critical calls | A rare phone call whose first sentence says what, how urgent, and whether to decide | idea | [vision §36](./vision.md#36-critical-voice-calls) |
| Wearables | Watch notification with quick actions | idea | [vision §48](./vision.md#48-wearables) |

## The companion and the agents

| Feature | What it gives Mohammed | Status | Why |
|---|---|---|---|
| AYLUL's own MCP tools | Core gives each agent tools for AYLUL's screen: set the character's state, show a task list | idea | [current direction](./vision.md#current-direction-2026-10-19) |
| Glanceable desktop presence | Drag-and-drop context and short spoken briefings (live status and quick approvals are built in the panel) | planned | [vision §18](./vision.md#18-desktop-companion) |
| Companion click-through and saved position | Clicks pass through the character's empty space; its position survives a restart | idea | [independent companion design §7](native/specs/2026-10-16-independent-companion-design.md) |
| Distribution and installer | A packaged desktop with an installer, its activity kept for a set time, its stored identity renamed | planned | [desktop architecture, OPEN blocks](native/specs/2026-10-26-desktop-architecture-design.md) |
| Partial updates | A release updates only the parts that changed (core, web, desktop, aylul, hook) from a signed release manifest, and Core keeps serving the previous protocol version for one release | planned: waits for the first MVP installer | versions and releases, layer 3: `docs/backend/plans/2026-12-16-versions-and-releases.md` at `1e566ff` |
| About Shadows | A Settings page listing each part's version and whether their protocol versions agree | planned: waits for the first MVP installer | versions and releases, layer 3: `docs/backend/plans/2026-12-16-versions-and-releases.md` at `1e566ff` |
| Marketplace sources | Agent extensions added from a marketplace, not only a folder | idea | [agents and panel §8](specs/2026-11-01-aylul-agents-and-panel-design.md) |
| Personal memory with controls | Preferences remembered, correctable and forgettable; never used as project truth | idea | [vision §10](./vision.md#10-two-kinds-of-memory), [§37](./vision.md#37-the-liaison-as-a-personal-representative) |
| Cost and token visibility | Model spend and token savings shown beside a decision (usage by provider and model is built in Settings) | idea | [vision §12](./vision.md#12-token-efficiency-as-a-product-feature), [§46](./vision.md#46-cost-and-budget-awareness) |
| Delegated policies | Explicit, scoped, reversible permission to approve small things without him | planned | [§24.6](../core/specs/2026-10-08-approval-authority-design.md#246-external-human-confirmation-and-assessment), [vision §38](./vision.md#38-delegated-policies) |
| An agent's context layers | Which context an agent keeps from turn to turn, each marked kept or not | idea (asked by Masada 2026-11-02, never answered) | `docs/shared/requests/2026-11-02-agent-context-layers.md` at `e78e07dc` |
| An agent's runtime capabilities | What the agent's runtime can do (files and diffs, terminal, model handoff, subagents), each marked available | idea (asked by Masada 2026-11-02, never answered) | `docs/shared/requests/2026-11-02-agent-runtime-capabilities.md` at `e78e07dc` |

## Beyond one machine

| Feature | What it gives Mohammed | Status | Why |
|---|---|---|---|
| Account server and devices | Sign-in, his devices, the same daemon locally and on the server | idea | [vision §20](./vision.md#20-pairing-model), [§21](./vision.md#21-secure-relay-architecture) |
| Teams | Roles and approval routing to the right person | idea | [vision §39](./vision.md#39-multi-user-and-team-mode) |
| Remote daemon | The desktop reaches a daemon on another machine, with settings that follow the person | idea | [desktop and companion design §10](native/specs/2026-10-20-aylul-desktop-web-companion-design.md) |
| Systems beyond Shadows | Adapters for CI, issue trackers and other agent systems | idea | [vision §41](./vision.md#41-integration-beyond-shadows) |
| Production companion | Explains incidents from linked AWS environments and follows up after the action | idea | [vision §46](./vision.md#46-cost-and-budget-awareness) |

## Adding to this list

A new idea goes first into [the vision](./vision.md), then gets one row here. A row changes
status in place; a delivered feature is removed.
