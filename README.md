<p align="center">
  <img src="apps/desktop/src-tauri/icons/128x128@2x.png" width="112" alt="The Shadows feather">
</p>

<h1 align="center">Shadows</h1>

<p align="center"><b>You keep the decisions. The agents do the work.</b></p>

Shadows runs AI coding agents on a whole project, from the first idea to checked commits, on
your own computer. It plans with you, gives each agent one clear task, checks what comes back,
and stops for you when something is yours to decide.

**AYLUL** is the assistant that stands beside it: a character on your desktop you can write to
or call, who tells you what your agents are doing and does things for you.

> Shadows is in active development. Windows is where it is used every day; the core and the web
> client are also checked on Linux. There is no installer yet: you build it from source.

## Why

Agents lose track as a project grows. Each one sees only the part it opened, forgets between
sessions, and writes again what already exists. Shadows keeps the understanding in the project
instead of in one conversation: the vision, the decisions and their reasons, the plan, the code
map. Each agent gets the part its task needs.

## What it does

| | |
|---|---|
| **Plan** | A Planner turns your idea into a vision, a map, a roadmap and tasks. You approve each one. |
| **Design** | A Designer draws the screens as working mockups. You mark what to change on the page itself. |
| **Build** | Executors work on tasks, together when the tasks are independent, each in its own copy of the code. |
| **Check** | The project's own checks run, and the Planner judges each result before it is merged. |
| **Ask** | Everything that waits for you is in one place. |
| **Assist** | AYLUL talks by text or live voice, in Arabic, English and Spanish, with the tools you give her. |

The agents run on Claude Code or Codex. AYLUL also has an engine of her own that speaks to
Anthropic, MiniMax or another provider you add with your key.

## Your data stays yours

- One local program keeps your projects, plans and conversations on your computer.
- What a model needs goes to the provider you chose.
- Approvals belong to you. An agent approves only what you asked it to.

## Run it

You need Rust 1.94+, Node 24, and Claude Code or Codex installed and signed in.

The web client, from the repository root, in two terminals:

```sh
cargo run -p shadows -- serve
```

```sh
npm --prefix web ci
npm --prefix web run dev
```

The Windows desktop app, with AYLUL: [apps/desktop/README.md](apps/desktop/README.md).

## How it is built

```text
web client ─┐
desktop ────┼─► shadows serve ─► projects · plans · runs · conversations ─► SQLite
agents ─────┘    (one program)                    │
                                                  └─► Claude Code · Codex · AYLUL's engine
```

| Folder | What it holds |
|---|---|
| [`crates/`](docs/codebase/README.md) | The core, in Rust |
| [`web/`](docs/frontend/codebase/README.md) | The client, in React |
| [`apps/desktop/`](apps/desktop/README.md) | The desktop app and AYLUL's character |
| [`docs/`](docs/README.md) | Designs, plans and the code map |

## Where it is going

Next: AYLUL uses the computer for you, as a plugin you add without rebuilding the app. The full
lists: [Shadows](docs/core/future.md) and [AYLUL](docs/aylul/future.md).

## Taking part

People start with [CONTRIBUTING.md](CONTRIBUTING.md). AI agents start with
[README_FOR_AGENTS.md](README_FOR_AGENTS.md).
