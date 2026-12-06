# External approvals, live (2026-12-06)

B-281's acceptance, on branch `feature/external-approvals-queue` at `da6525a5` (all of B-276 to
B-280, B-282 to B-284 and F-158 to F-164 built). Mohammed accepted this run as B-281 done.

## Setup

- `shadows serve` from the dev launch config (port 4318), the web from Vite (port 5173).
- Project `testing11`, which already held an approved vision, map and roadmap from an earlier
  external run (7 answered proposals, none waiting).
- The external agent: the controller's Claude Code session, connected to `/mcp` with the user
  config's external connection `0e12c573-6a6d-4d15-b264-ee0391df11a4` (no name). The MCP
  calls went over HTTP JSON-RPC from that session, since its MCP client had failed to connect
  while the daemon was down.

## Runs

1. **The instructions arrive on connect.** `initialize` answered with `instructions`: "Shadows
   records the person's approvals. When you propose a vision, map, roadmap or decision, ask the
   person with your question tool before approving it, and approve only on their Accept. Never
   approve without asking."
2. **A proposal waits for the person.** `decision_propose` made D1 v1 (`state: proposed`,
   `connection_id` stamped, `thread_id: null`). The Waiting page showed one card: "Decision D1",
   "From an external agent", title, text, rationale, source, and Accept, Skip and Decline. The
   sidebar showed "Waiting for you" first in the project with a badge of 1, and a dot on the
   project row.
3. **Accept on the web.** Mohammed clicked Accept on D1's card. `approved_by` became
   `{principal: user:local, agent: human}`; the card and the badge went away without a reload,
   and "No longer waiting" read "Approved by you". The agent's later `decision_accept` on D1 v1
   was refused `DECISION_STALE: D1 v1 is not its latest proposed revision`.
4. **Ask, then approve through the connection.** `decision_propose` made D2 v1. The agent asked
   with AskUserQuestion (the proposal's text and rationale, Accept and Decline); Mohammed chose
   Accept; `decision_accept` returned `state: accepted`, `approved_by: {principal: user:local,
   agent: external:f0cee853-75df-4643-901c-32b66dc82b22}`. "No longer waiting" read "Approved
   through an external agent": the connection has no name, so the page used its fallback.

## Not run

- A vision proposal (the plan's run 1 used the vision; this run used decisions).
- Decline in the agent's question, and a v2 after it.
- A headless `claude -p` proposal left waiting.
- Skip and Decline on the Waiting page.

## Observed

- `DECISION_STALE`'s text on an already accepted revision says "not its latest proposed
  revision", which reads as if a newer revision exists.
