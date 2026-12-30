# For the agents who work on Shadows

One page: what to read, what is next, what needs fixing, and how work moves here. The rules are
in [`CLAUDE.md`](../CLAUDE.md) (Claude Code) and [`AGENTS.md`](../AGENTS.md) (Codex); this page
does not repeat them.

## Before you start

1. Read your rules file, then the page of your side:
   [backend](backend/AGENTS.md), [frontend](frontend/AGENTS.md), [AYLUL](aylul/AGENTS.md).
2. Find your task in that side's `stages.md`. No task there, and nobody asked you for the work:
   do not start it.
3. Open the code it names. Core starts at `crates/shadows-core/src/app.rs`. The code is the
   truth; where a document disagrees, fix the document.

## What is next

| Order | Goal | State | Where |
|---|---|---|---|
| 1 | Auto stops asking about ordinary steps | plan waits for Mohammed's approval | [design, part 1](aylul/specs/2026-12-31-computer-plugin-and-auto-review-design.md#part-1-auto-reviews-instead-of-asking) |
| 2 | Shadows plugins: added to the app without rebuilding it | plan waits for Mohammed's approval | [design, part 2](aylul/specs/2026-12-31-computer-plugin-and-auto-review-design.md#part-2-shadows-plugins) |
| 3 | Computer control, our own, as the first plugin | plan waits for Mohammed's approval | [design, part 3](aylul/specs/2026-12-31-computer-plugin-and-auto-review-design.md#part-3-the-computer-plugin) |

"Waits for approval" means nobody builds it yet. Its tasks enter `stages.md` after he approves.

## What needs fixing

| What | Where |
|---|---|
| Auto asks before every click and wait, because the tool as a whole calls itself destructive | part 1 above |
| Waking the Planner less, and going on after a usage limit (B-330 to B-337) | [backend stages](backend/stages.md) |
| Their screens (F-207 to F-210), which wait for the backend | [frontend stages](frontend/stages.md) |
| Live acceptance still open: B-199, B-262, B-290 | [backend stages](backend/stages.md) |

## Later

What is meant and not built, one line each: [Shadows](core/future.md), [AYLUL](aylul/future.md).
These lists decide nothing. A new idea goes into the vision first ([Shadows](core/vision.md),
[AYLUL](aylul/vision.md)), then gets one row.

## How work moves

```text
idea ─► vision ─► future list ─► short plan ─► Mohammed approves ─► stages.md ─► build ─► review ─► PR
```

- A small fix skips to `stages.md`, or straight to its commit.
- A new service, workspace or route family always needs the plan and the approval.
- Finish with: what changed, what ran, what failed, what you did not check.

| Who | Does |
|---|---|
| Mohammed | Decides, approves, merges |
| The lead of a side (Hamoud: backend, Masada: frontend and desktop) | Plans with him, keeps `stages.md`, sends tasks, reviews |
| Builder | Builds one task and tests it |
| Fixer | Finds one failure's root cause and fixes it |

The Claude Code roles are in [`.claude/agents/`](../.claude/agents/), the Codex roles in
[`.codex/agents/`](../.codex/README.md).

## Keeping this page true

Whoever changes what is next changes the first table in the same commit. A finished row leaves.
