# Computer control as a plugin, and an Auto that reviews

Date: 2026-12-31. **Status: planned, nothing built.** Mohammed approved the
`shadows-plugins` repository and put the work on the future list for whoever takes it. He asked:
Auto should not ask at every step, and the computer control should be our own,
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

Our own version, from Mohammed's fork of Wingmode, in `computer/` of `shadows-plugins`.

- **Taken:** the screen, the controls, the mouse and keyboard, the safety rules, the marks on the
  screen, and the MCP side.
- **Left:** its app, voice, model providers, flight log and `fly`. AYLUL is the pilot.
- **Licence:** Wingmode is Apache-2.0 and MIT. Their texts and notices stay. Its name and logo may
  not be used for a changed version, so ours is named **Shadows Computer**, "based on Wingmode".
- **Better than today:**
  1. `look`, `act` and waiting become separate tools, so a wait never counts as an action.
  2. A held step tells AYLUL's conversation, the character and a live call that it waits. The yes
     is still a real press on the computer.
  3. Old screen pictures leave the conversation's context.
  4. Arabic buttons and staying out of AYLUL's window, already in the fork, stay.

Done when: a person installs it in Settings, asks AYLUL to open YouTube and play something, and is
asked nothing; then asks her to send an email, and is asked once.

## Tasks

Each is one pull request. 1 to 4 and 5 to 7 can be done at the same time by two people.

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

**Shadows Computer (`shadows-plugins`)**

5. **The workspace.** `computer/` with the parts named in part 3, the licences and notices, our name,
   and checks on Windows. It runs by hand as an MCP server in AYLUL, as Wingmode does today.
6. **Its tools.** Waiting becomes its own tool that says it only reads. Old pictures leave the
   context (this half is in `shadows-assistant`).
7. **A held step is heard.** The conversation, the character and a live call say that it waits.

**Plugins in the app**

8. **The release.** `shadows-plugins` builds, signs and lists a package. Needs Mohammed's key.
9. **Core.** `core-extensions` reads the index, checks the signature and checksum, installs, updates
   and removes, and starts the older version again when a new one does not start. Tests: a changed
   file, a wrong signature and a cut download are refused and leave nothing behind.
10. **Settings › Library.** The *Shadows plugins* list, with install, update, remove and the agents
    that have each.

## Open

- The reviewer's cost is the person's provider's: one small request for each reviewed call. Task 4
  measures it.
