# AYLUL's own engine: an assistant that talks to the model itself

Date: 2026-12-25. Status: slice 1 built on `claude/shadows-next`; slices 2 to 5 agreed, not
built. Decided in conversation with Mohammed on 2026-12-25.

It replaces the [brain design](2026-10-19-aylul-claude-code-brain-design.md) for agents that
choose it. Agents on Claude Code keep working as they do.

## 1. Why

- A person wants to talk with AYLUL live and plan with it. The spoken conversation today is a
  chain (record, wait for silence, transcribe, a Claude Code turn, read the reply aloud), and
  no better voice makes that a conversation. A live voice model needs a brain behind it that
  answers fast and has tools.
- An assistant is not a coding agent. Claude Code brings files, commands and a long prompt that
  AYLUL must be told not to use, and it does not see the person's projects.
- The person chooses the model: Claude through an API key, MiniMax, or any gateway that speaks
  the Messages API.

A Claude subscription does not serve this engine: Anthropic allows it in its own programs only.
The monthly API credit of the Max, Ultra and Team plans does, through an ordinary key.

## 2. How it is built

```text
web ── thread, turn ── core-harness ── ACP ── shadows assistant ──┬─ relay /provider ── provider
                                                                  └─ /mcp and the agent's servers
```

- **It is an ACP agent** (`crates/shadows-assistant`), started as the daemon's hidden
  subcommand `shadows assistant`. So streaming, tool cards, permission cards, steering, stop,
  usage and the choice of model are what every other session has, and no screen is its own.
- **Anthropic's Rust SDK speaks to every provider**, always through the daemon's relay. The
  process holds a pass and never a key.
- **An agent chooses its engine** (`aylul_agent.engine`). A conversation that changes engine
  goes on from its latest messages.
- **Its conversations** are lines in `<agent home>/conversations/<id>.jsonl`, only ever added
  to: the API ties a model's reasoning to what came before it.
- **It sums a conversation up** when three quarters of the model's window are full.

## 3. What it may do

- It reads every project through a grant of its own kind (`GrantKind::Assistant`). `projects`
  answers all of them at a glance; every other tool names one by `project_id`. The kind has no
  tool that writes, and the writers refuse it.
- It has no files, no commands and no plugins. It has the agent's skills, MCP servers, add-ons
  and tool rules.
- A tool of another server asks the person first unless it says that it only reads or the person
  allowed it. In Auto nothing is asked but what says that it destroys.
- On Anthropic's own service it also searches the web, which is billed by the search.

## 4. What comes next

| Slice | What |
|---|---|
| 2 | Built: a live call with AYLUL, the Planner or the Designer. A speech-to-speech model listens and speaks, and hands work to the conversation's own agent. Gemini Live 1 is the voice; GPT-Live beside it is meant, not built (`crates/core-speech/src/live.rs`, `web/src/app/live/`). The animated character is who the person talks to: on the call's card, and on the desktop, where Call in her panel starts it |
| 3 | Memory the person reads, corrects and deletes; planning an idea into a brief that goes to the Planner on the person's yes |
| 4 | The desktop's browser: it looks on its own; sending, buying and deleting ask |
| 5 | Making agents and handing them work |

Approvals stay a button: a word heard wrong must not approve anything.
