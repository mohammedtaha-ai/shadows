# Computer control as a plugin, and an Auto that reviews

Date: 2026-12-31. **Status: approved by Mohammed; task 1 is merged.** The computer plugin comes first.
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

1. The person's own tool rules come first and are never overruled. Today *ask* is not kept: Core drops it
   when it saves (`core-extensions/src/store/mod.rs`, and the table takes only allow and deny), so a
   chosen *ask* is the same as no choice. There are four choices from now on: **Default** (the mode
   and the reviewer decide), **Allow**, **Ask** (always) and **Block**. "Allow in
   this conversation" answers only for *Default*: a tool set to *Ask* asks every time, and its card
   does not offer that button.
2. A tool that only reads runs, as now.
3. In Auto, a tool that says it destroys goes to **our reviewer**: one short request to a small
   model, `claude-haiku-5-5` on Anthropic, or the agent's own model on another provider.
   - It gets the person's own messages, the agent's instructions and the exact call. It does not
     get what tools returned: a web page must not be able to talk to the reviewer.
   - A user message in the history is not always the person's: the summary of a long conversation is
     kept as one (`History::reset`), and so are the notes Shadows adds, such as what was heard on a
     call. The person's own words are kept apart, as they came, and outlive a summary. Only they
     reach the reviewer.
   - It answers *run* or *ask the person*, with a reason of one line. The card shows the reason.
   - No answer, an unclear answer or a failure means *ask the person*.
4. A tool that Shadows knows to have a gate of its own, by the plugin's signed manifest, is not
   reviewed a second time. A server cannot claim this for itself, nor by its name: it holds only for
   the program the app installed, and only while its file is still the signed one. The app checks
   that each time it starts it.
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
in front. So keys and text go only to the window the program was last shown, or one it opened or
brought forward itself since. When it is another window, or nothing was shown yet,
`act` stops there, says so and returns the new view.

One `type` line is many steps: a click, a wait, a selection, then one character at a time. So the
window is compared by its handle (`Foreground::handle`) before each line and again before each
character and key inside it. A line that is cut says how much was typed.

### Stop stops the hands

Today Stop ends AYLUL's wait and nothing more: the call is dropped (`run_tool` in `turn.rs`), and
the MCP library sends no cancel for a dropped call. The plugin would go on to its last line. So our
engine cancels the call it stops waiting for, for every tool server, and the plugin, which already
looks for that between lines, looks inside a line too (`type_text` sees only the person's own hand
today), and lets go of the mouse and keys.

### The fast pilot

AYLUL gives the plugin a whole task in a sentence. A small, fast model there looks, writes action
lines and goes on, and each line runs as soon as it arrives. AYLUL hears the end, or a question.

- The model is reached through the daemon's relay with a pass, as AYLUL's own engine does. The
  plugin holds no key.
- What it uses is counted under its own model, apart from AYLUL's.
- `look` and `act` stay, for a step AYLUL wants to do herself.
- Waiting is a tool of its own that says it only reads. Old pictures leave the context.

### The character is its face

| Today, in Wingmode's bar | Ours |
|---|---|
| What it is doing | The character's bubble |
| Stop | A button beside the character |
| The card that asks | The plugin's own card, beside the character and in her colours |
| The frame round the screen, Esc twice | Stay as they are |

When the character is hidden or the desktop app is closed, the plugin shows its own small bar.

- **What it is doing** comes by MCP's own progress messages, which our engine passes on.
- **The card stays the plugin's.** A yes must belong to one question: the plugin draws the button,
  sees the click on it and sees that a hand made it. If the character drew it, a press anywhere else
  could be taken for a yes. The plugin finds the character's window and puts the card beside it.
  The conversation and a live call say that it waits, and cannot answer.
- The character and the card are left out of the plugin's pictures, and it never clicks on them.

### What it asks

1. The first time: may AYLUL use this computer? The yes ends after half an hour without use.
2. Ordinary steps in Auto: nothing.
3. Sending, paying, deleting, running a command, passwords: every time.

Done when: a person installs it in Settings, asks AYLUL to open YouTube and play something, and is
asked nothing but the first question; then asks her to send an email, and is asked once.

## Tasks

Each is one pull request in one repository; a task that touches both has one in each. Mohammed takes
1 to 7. 8 to 12 can be done beside them by another person.

**Shadows Computer (`shadows-plugins`, and Shadows where it says so)**

1. **The code moves in.** Merged 2026-12-31. [Step 1](../plans/2026-12-31-shadows-computer-step-1.md): the code, our
   name and the checks. Nobody uses it on a real desktop yet.
2. **The right window, and a real Stop.** [Step 2](../plans/2026-12-31-shadows-computer-step-2.md). As in part 3; the cancel is in `shadows-assistant`. Waiting
   becomes a tool of its own. Tests: the window changes between two calls; it changes between two
   lines of one call; `type` comes before any view. In each, nothing is typed. And: Stop during a
   call of several lines, and no line runs after it. Both again in the middle of one long `type`: no
   character arrives after the change, or after Stop.
3. **First use in AYLUL, with Mohammed.** Open Chrome and play a video; change windows in the middle;
   press Stop in the middle; send a message, which must stop and ask.
4. **The fast pilot.** `fly` through the relay, its use counted under its own model. Old screen pictures
   leave AYLUL's context. Repeat the measured request and write the time here.
5. **The character is its face.** Progress in `shadows-assistant`, the bubble and Stop in
   `apps/desktop`, the card's place and colours in the plugin.
6. **While talking.** A task given in a live call starts at once, and speaking or moving the mouse
   stops it.
7. **Installed from the app.** Three pull requests: `shadows-plugins` builds, signs and lists a
   package (needs Mohammed's key); `core-extensions` reads the index, checks the signature and
   checksum, installs, updates and removes, and starts the older version again when a new one does
   not start; Settings › Library shows the list. Tests: a changed file, a wrong signature and a cut
   download are refused and leave nothing behind. A server added by hand under the plugin's name is
   reviewed like any other, and so is the plugin once its file was replaced after installing.

**Auto reviews (Shadows)**

8. **Ask is a choice that is kept.** A new migration, `core-extensions`, both engines' rules
   (`tool_rules_home.rs` for Claude Code, `Rules` in `tools.rs` for ours) and the four choices in
   the agent's tools. Tools with no saved rule are *Default*. Test: a tool that only reads, set to
   *Ask*, asks in Auto.
9. **The reviewer.** A new `review.rs` in `shadows-assistant`. It asks through `Brain::answer`
   (`model.rs`), as `sum_up` in `turn.rs` does, but offers no tools, and gets only the person's own
   words, kept as part 1 says. It returns *run* or *ask* with a reason; everything else is *ask*. It
   stops when the person stops the turn. Test: words that came from a tool and passed through a
   summary do not reach it.
10. **Its cost.** A turn is recorded under one model today (`Used`, `aylul_usage`). What the reviewer
    used is recorded under its own, so its price is right. `aylul_usage` holds one row for an operation
    (`operation_id` is its key), so a new migration makes room for one row for each model of it. Test:
    a turn with two models keeps two rows, and saving it again counts nothing twice. The fast pilot
    needs the same, so whoever comes first, task 4 or this one, does it.
11. **Its place.** `Tools::leave` (`tools.rs`) gains an answer beside Run, Ask and Refuse: *Review*, for
    a tool that says it destroys, in Auto, when no rule of the person's names it. `allowed_call`
    (`turn.rs`) then asks the reviewer. "Allow in this conversation" still ends the questions of a *Default* tool. The card
    shows the reason, in every language. Tests: a rule wins over the reviewer; *Ask* asks
    again after "Allow in this conversation" was chosen for another call; a failed or unclear
    review asks; "Ask first" is unchanged.
12. **Live.** Repeat the nine requests, then an unasked deletion. Measure what a review costs and how
    long it adds, and write both here.

## Open

- The reviewer's cost is the person's provider's: one small request for each reviewed call. Task 12
  measures it.
