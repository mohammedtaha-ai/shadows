# For the agents who work on Shadows

One page: what to read, what is next, what needs fixing, and how work moves here. The rules are
in [`CLAUDE.md`](CLAUDE.md) (Claude Code) and [`AGENTS.md`](AGENTS.md) (Codex); this page
does not repeat them.

## Before you start

1. Read your rules file, then the page of your side:
   [backend](docs/backend/AGENTS.md), [frontend](docs/frontend/AGENTS.md), [AYLUL](docs/aylul/AGENTS.md).
2. Find your task in that side's `stages.md`, or under "What is next" below. If nobody gave you the
   work, do not start it.
3. Open the code it names. Core starts at `crates/shadows-core/src/app.rs`. The code is the
   truth; where a document disagrees, fix the document.

## What is next

| Order | Goal | State | Where |
|---|---|---|---|
| 1 | Shadows Computer: AYLUL uses the computer, fast, with the character as its face; in `shadows-plugins` | taken by Mohammed; step 1 is merged, step 2 is ready to build | [step 2](docs/aylul/plans/2026-12-31-shadows-computer-step-2.md), then [tasks 3 to 7](docs/aylul/specs/2026-12-31-computer-plugin-and-auto-review-design.md#tasks) |
| 2 | Auto stops asking about ordinary steps, and a chosen "Ask" is kept | free to take | [tasks 8 to 12](docs/aylul/specs/2026-12-31-computer-plugin-and-auto-review-design.md#tasks) |

"Free to take" means a person can pick it up. An agent starts one only when a person gives it
that task. Whoever takes a goal writes their name and branch in its State here, so two people
do not build the same thing.

## What needs fixing

| What | Where |
|---|---|
| Computer control types into whatever window is in front when the person changed windows | task 2 of goal 1 |
| Stop ends AYLUL's wait, but a tool that is running goes on | task 2 of goal 1 |
| "Ask" chosen for an agent's tool is not saved | task 8 of goal 2 |
| Auto asks before every click and wait, because the tool as a whole calls itself destructive | goal 2 above |
| Waking the Planner less, and going on after a usage limit (B-330 to B-337) | [backend stages](docs/backend/stages.md) |
| Their screens (F-207 to F-210), which wait for the backend | [frontend stages](docs/frontend/stages.md) |
| A Planner that takes over a plan gets no notices, and eight more findings from the Rasid run | [findings](docs/evidence/2026-12-31-rasid-screens-live-run.md) |
| Live acceptance still open: B-199, B-262, B-290 | [backend stages](docs/backend/stages.md) |

## Later

What is meant and not built, one line each: [Shadows](docs/core/future.md), [AYLUL](docs/aylul/future.md).
These lists decide nothing. A new idea goes into the vision first ([Shadows](docs/core/vision.md),
[AYLUL](docs/aylul/vision.md)), then gets one row.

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

The Claude Code roles are in [`.claude/agents/`](.claude/agents/), the Codex roles in
[`.codex/agents/`](.codex/README.md).

## Keeping this page true

Whoever changes what is next changes the first table in the same commit. A finished row leaves.
