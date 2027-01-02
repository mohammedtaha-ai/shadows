# What an agent goes on to do by itself is a turn too: Plan

Status: **approved and built, 2027-01-02.**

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

1. **A follow-up is a turn.** The adapter announces such work as a task of type `turn` and says when it ends, so
   nothing is guessed from the words that arrive. Shadows begins a turn for it: no message from the person, the same entries, stream and Stop as any other. It
   acts for whoever the turn before it did.
2. **It ends when the adapter says so,** with that task. A session that closes ends it too, as failed.
3. **A message sent meanwhile waits in the queue,** as it does during any turn. The adapter takes no
   steering into such work, so Send now leaves the message waiting too.
4. **Its tokens count,** from Claude Code's own result of that work, which the adapter forwards when asked
   (`emitRawSDKMessages`). If it gives none to us, the attempt's
   tokens read "unknown", never a smaller number.
5. **An attempt's own turns include it.** The attempt stays open until it ends. Shadows wakes an executor only when
   the agent did not go on by itself 5 seconds after its last background command ended.
6. **The conversation says why it began:** "Went on by itself", with the adapter's line on what ended.

## Tests

- Live, on Claude: a turn that leaves a 20 s command in the background and ends. Its follow-up is shown, counted, and
  the thread reads as busy meanwhile.
- A message sent during a follow-up is delivered once, after it.
- Stop ends a follow-up.

## Not known yet

- Codex: whether it ever goes on by itself. If not, nothing changes for it.
