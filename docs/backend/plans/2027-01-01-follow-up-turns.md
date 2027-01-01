# What an agent goes on to do by itself is a turn too: Plan

Status: **waits for Mohammed's approval.**

**Goal:** when a command an agent left in the background ends, and the agent goes on by itself, the person reads
its words as they come, and its work and tokens count.

## What happens today (proven on Rasid, 2027-01-01)

- A turn of Shadows ends with the answer to its prompt. Claude Code then starts again by itself when its background
  command ends. Its words and tool calls reach Shadows' connection, and nobody reads them: no turn holds the
  thread's events.
- The Planner wrote two whole answers to Mohammed this way, at 20:24 and 20:28 UTC. Neither was shown.
- T10's third attempt reported and ended this way. Its usage holds only the part before.
- The thread reads as idle while the agent works, so a check, a restart or another task may begin over it.

## What is built

1. **A follow-up is a turn.** When no turn holds a session's events and the agent's own words or a tool call arrive,
   Shadows begins a turn for them: no message from the person, the same entries, stream and Stop as any other. It
   acts for whoever the turn before it did.
2. **It ends when the adapter says so.** The usage report that closes such work names its origin
   (`_claude/origin`). A session that closes ends it too, as interrupted.
3. **A message sent meanwhile waits in the queue,** as it does during any turn, or steers it with Send now.
4. **Its tokens count,** from the numbers the adapter gives for that work. If it gives none to us, the attempt's
   tokens read "unknown", never a smaller number.
5. **An attempt's own turns include it.** The attempt stays open until it ends. Shadows wakes an executor only when
   the agent did not go on by itself a few seconds after its last background command ended.
6. **The conversation says why it began:** "Went on after a background command ended".

## Tests

- Live, on Claude: a turn that leaves a 20 s command in the background and ends. Its follow-up is shown, counted, and
  the thread reads as busy meanwhile.
- A message sent during a follow-up is delivered once, after it.
- Stop ends a follow-up.

## Not known yet

- Whether the adapter's tokens for such work reach us on the protocol version we use. The first step checks it.
- Codex: whether it ever goes on by itself. If not, nothing changes for it.
