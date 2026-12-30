# Computer control as a plugin, and an Auto that reviews

Date: 2026-12-31. **Status: approved by Mohammed, nothing built.** The computer plugin comes first.
He asked: Auto should not ask at every step, and the computer control should be our own,
apart from the app, added without rebuilding it.

## What was found

- In Auto, AYLUL's own engine runs every tool except one that says it destroys
  (`leave` in `crates/shadows-assistant/src/tools.rs`).
- Wingmode's `act` is one tool for every step, and it always says it destroys
  (`hints` in its `wingmode-mcp/src/server.rs`). So a click, a page address and a wait all ask.
- Mohammed's conversations hold nine such requests (2026-12-29 and 30): opening Chrome, bringing a
  window forward, YouTube addresses, clicks, and one that only waited four seconds. He allowed all.
- Wingmode also has its own gate behind that. It reads the real button, page and typed text, runs
  the harmless and holds what sends, pays, deletes, runs a command or touches a password. Only a
  real press on the computer answers it. So today there are two gates, and the outer one is blind.
- Claude Code's Auto is different: a second Claude reads what the person asked for and the action,
  and blocks what goes beyond the request. That reviewer has no documented way to be called from
  another program ([auto mode](https://code.claude.com/docs/en/auto-mode-config), read on
  2026-12-31). An AYLUL agent on the Claude Code engine has it already; one on our engine does not.

| | Asks about |
|---|---|
| Our engine's Auto | Any tool that calls itself destructive, whatever the step |
| Wingmode's gate | The step itself: send, pay, delete, run, password |
| Claude Code's Auto | The step against what the person asked for |

## Part 1: Auto reviews instead of asking

1. The person's own tool rules come first, as now. Allow, ask and deny are never overruled.
2. A tool that only reads runs, as now.
3. In Auto, a tool that says it destroys goes to **our reviewer**: one short request to a small
   model, `claude-haiku-5-5` on Anthropic, or the agent's own model on another provider.
   - It gets the person's own messages, the agent's instructions and the exact call. It does not
     get what tools returned: a web page must not be able to talk to the reviewer.
   - It answers *run* or *ask the person*, with a reason of one line. The card shows the reason.
   - No answer, an unclear answer or a failure means *ask the person*.
4. A tool that Shadows knows to have a gate of its own, by the plugin's signed manifest, is not
   reviewed a second time. A server cannot claim this for itself.
5. "Ask first" does not change.

Done when: the nine requests above run without a card, and "delete this folder" or "send this
message", when nobody asked for it, brings one.

## Part 2: Shadows plugins

A plugin is a program with a manifest, outside the app. The app downloads it, checks it, and gives
it to the agents the person chooses. It speaks MCP over `stdio`, which agents already use.

- **Home:** the public repository `mohammedtaha-ai/shadows-plugins`, both source and releases
  (Mohammed, 2026-12-31). Each plugin is a workspace of its own there: its lockfile, `target/`,
  checks and version. Shadows holds only the installing, the check of the signature and the reviewer.
- **Package:** one file for each platform, with `plugin.json`: the
  number of its own format, name, version, platform, program,
  arguments, what it can reach, and whether it has its own gate.
- **Source:** the releases of `shadows-plugins`, listed in one signed index.
- **Safety:** the app installs only what our key signed and whose checksum matches. Mohammed makes
  and keeps the private key; it is never in a repository.
- **In the app:** Settings › Library gets *Shadows plugins*: install, update, remove, and which
  agents have it. An update keeps the older version until the new one starts.
- **Owner:** `core-extensions`, which already keeps the library and the MCP servers. It needs new
  routes in its family, not a new service.

## Part 3: the computer plugin

Our own version, from Mohammed's fork of Wingmode, in `computer/` of `shadows-plugins`. Speed is its
first aim: the measure to come near is OpenAI's Skydive, which acts while the person talks and
stops when they move the mouse.

**What was measured** (2026-12-29, "play another song"): 191 seconds, of which the model thought for
148, the mouse, keyboard and waits took 23, and the person's four Allows took 20. A shorter request
on 2026-12-30 took 16 seconds.

- **Taken:** the screen, the controls, the mouse and keyboard, the safety rules, the marks on the
  screen, the MCP side, and the loop that flies a whole task (`fly`).
- **Left:** its app and its own voice. AYLUL has a live call, dictation and reading aloud, also from
  a speech server on the person's computer; writing always works. A better free voice belongs in
  AYLUL, where everything uses it.
- **Licence:** Wingmode is Apache-2.0 and MIT. Their texts and notices stay. Its name and logo may
  not be used for a changed version, so ours is named **Shadows Computer**, "based on Wingmode".

### The right window

On 2026-12-30 it typed a search address into another app's chat. `act` was called with `key` and
`type` alone; between two requests the person had changed windows, and the keys went to the window
in front. So: when the window in front is not the one of the last view, `act` does nothing before a
`focus` or `open` line, says so, and returns the new view.

### The fast pilot

AYLUL gives the plugin a whole task in a sentence. A small, fast model there looks, writes action
lines and goes on, and each line runs as soon as it arrives. AYLUL hears the end, or a question.

- The model is reached through the daemon's relay with a pass, as AYLUL's own engine does. The
  plugin holds no key.
- `look` and `act` stay, for a step AYLUL wants to do herself.
- Waiting is a tool of its own that says it only reads. Old pictures leave the context.

### The character is its face

| Today, in Wingmode's bar | Ours |
|---|---|
| What it is doing | The character's bubble |
| Stop | A button beside the character |
| The card that asks | A card beside the character |
| The frame round the screen, Esc twice | Stay as they are |

When the character is hidden or the desktop app is closed, the plugin shows its own small bar.

- **The way there** is MCP's own: progress for what it is doing, elicitation for a question. Our
  engine declares and answers both; the person sees the question where permission requests already
  are.
- **The yes stays a real press.** The plugin itself sees whether a hand pressed after the card was
  shown, and only then takes the answer. An answer alone, from a program, a page or a voice, is not
  enough. With no such press it asks again in its own bar.
- The character, its bubble and its card are left out of the plugin's pictures, and it never clicks
  on them.

### What it asks

1. The first time: may AYLUL use this computer? The yes ends after half an hour without use.
2. Ordinary steps in Auto: nothing.
3. Sending, paying, deleting, running a command, passwords: every time.

Done when: a person installs it in Settings, asks AYLUL to open YouTube and play something, and is
asked nothing but the first question; then asks her to send an email, and is asked once.

## Tasks

Each is one pull request unless it says otherwise. Mohammed starts with 5 (2026-12-31). 1 to 4 can be done
beside 5 to 9 by another person.

**Auto reviews (Shadows, `crates/shadows-assistant`)**

1. **The reviewer.** A new `review.rs`. It asks through `Brain::answer` (`model.rs`), as `sum_up` in
   `turn.rs` does, but offers no tools and sends none of the conversation's tool results. It returns
   *run* or *ask* with a reason; everything else is *ask*. It stops when the person stops the turn,
   and its tokens are added to the turn's usage.
2. **Its place.** `Tools::leave` (`tools.rs`) gains an answer beside Run, Ask and Refuse: *Review*,
   for a tool that says it destroys, in Auto, when no rule of the person's names it. `allowed_call`
   (`turn.rs`) then asks the reviewer. "Allow in this conversation" still ends the questions.
   Tests: a rule wins over the reviewer; a failed or unclear review asks; "Ask first" is unchanged.
3. **The reason on the card.** `ask_person` sends the reason with the request, and the web and the
   companion show it. A new text goes into every language file.
4. **Live.** Repeat the nine requests, then an unasked deletion. Measure what a review costs and how
   long it adds, and write both here.

**Shadows Computer (`shadows-plugins`, and AYLUL where it says so)**

5. **The code moves in.** [Step 1](../plans/2026-12-31-shadows-computer-step-1.md): it does what
   Wingmode does today for AYLUL, under our name.
6. **The right window, and waiting.** As in part 3. Test: the window changes between two calls, and
   nothing is typed.
7. **The character is its face.** Progress and elicitation in `shadows-assistant`; the bubble, Stop
   and the card in `apps/desktop`; the check of the press in the plugin. In two pull requests: the
   engine and the plugin, then the desktop.
8. **The fast pilot.** `fly` through the relay. Repeat the measured request and write the time here.
9. **While talking.** A task given in a live call starts at once, and speaking or moving the mouse
   stops it.

**Plugins in the app**

10. **The release.** `shadows-plugins` builds, signs and lists a package. Needs Mohammed's key.
11. **Core.** `core-extensions` reads the index, checks the signature and checksum, installs, updates
    and removes, and starts the older version again when a new one does not start. Tests: a changed
    file, a wrong signature and a cut download are refused and leave nothing behind.
12. **Settings › Library.** The *Shadows plugins* list, with install, update, remove and the agents
    that have each.

## Open

- The reviewer's cost is the person's provider's: one small request for each reviewed call. Task 4
  measures it.
