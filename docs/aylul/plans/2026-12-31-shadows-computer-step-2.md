# Shadows Computer, step 2: the right window, and a real Stop

For the builder. The why is in the
[design, part 3](../specs/2026-12-31-computer-plugin-and-auto-review-design.md#part-3-the-computer-plugin),
"The right window" and "Stop stops the hands". Step 1 is merged (`shadows-plugins` pull request 1).

| Part | Repository | Branch |
|---|---|---|
| 1 to 3 | `E:/Globalprojects/shadows-plugins` | `feat/right-window-and-stop`, cut from a freshly fetched `origin/main` |
| 4 | `E:/Globalprojects/shadows` | `claude/shadows-computer`, which is checked out there |

- **Commits:** one for each part, each building. Stage by name. No push.
- **Never on a real desktop:** nothing here calls `look`, `act` or `wait` of the built program. Mohammed
  does that in step 3.
- **Stop and report** when the code is not as described here, or when a rule below would break
  something a copied test protects.

## 1. Keys go only to the window that was seen

In `computer/crates`. Today `Hands::act` looks silently when it has no view and types into whatever
is in front.

**What a window is.** `Injector` (`wingmode-core/src/traits.rs`) gets `front_window() -> Option<isize>`:
the window in front, as the number of the window that owns it. On Windows that is
`GetAncestor(GetForegroundWindow(), GA_ROOTOWNER)`, so a dialog counts as the window it belongs to.
The default is the handle of `foreground()`. It must be cheap: it runs before every character.

**Where keys may go.** `Seen` (`pilot/seen.rs`) keeps one target for keys: *none yet*, or a window. An
`Option<isize>` alone is not enough: `None` from `front_window` means that there is no window in front.

| When | The target becomes |
|---|---|
| A view is made for the program (`look`, and the views of the `fly` loop) | The window in front, read before the view and again after it. If they differ, look again once, then *none yet* |
| The silent view at the start of `act`, and after `forget` | *None yet* |
| `focus` succeeded | The window in front, once its title is the one `focus_window` returned. Wait up to 500 ms for that; otherwise *none yet* |
| `open` succeeded | The window in front, when its title or app has the opened name, or when an address was opened and the app is one of `BROWSERS`. Otherwise *none yet* |
| A click, or the click inside `type e3` and `type @x,y` | The window that was under the point, once it is in front. Wait up to 300 ms for that; otherwise *none yet* |
| Any other line | Unchanged |

**The check.** `front_window` is compared with the target:

- before a `key` line;
- before Ctrl+A, Ctrl+End and Backspace inside a `type` line;
- before each character, and before a paste and each Enter after it. For this, `put_in` (`pilot/moves.rs`)
  sends one character for each `type_text` call.
- again after a hold was approved, by the same check, right before the keys.

Clicks, the wheel and `act_natively` need no such check: they go to a point or to a control. The
existing checks there stay.

**When it does not match,** the line ends, the lines after it do not run, and `act` returns the new
view, as a `skip` does. The note says how much was typed, by count and never the text, and names the app
in front, never its title:

```text
type "…"  # stopped after 12 of 40 characters: chrome.exe is no longer in front, notepad.exe is. Use focus before you type again
```

With *none yet* it says to `look` or `focus` first. Say the same rule in one sentence in `LINES` and
`INSTRUCTIONS` of `wingmode-mcp/src/server.rs`.

**Tests**, in `pilot/tests_hands.rs` with the `Desk` of `tests_world.rs`. Give `Desk` a way to change its
front window after a number of characters, and let its log join the characters of one line again, so
the copied tests keep their expectations.

1. The window changes between two calls: `act` with `key ctrl+l` and `type "x"` presses nothing.
2. It changes between two lines of one call: the first line ran, the second did not.
3. It changes in the middle of one `type`: no character after the change, and the note has the count.
4. `type` before any view: nothing is typed, and a view comes back.
5. `focus` that did not bring its window forward, then `type`: nothing is typed.
6. A dialog of the same window comes up: typing goes on.

## 2. Stop reaches into a line

The server already sets `Job::cancelled` when the call is cancelled, and `Op::stop_requested` reads
it. Inside a line nobody asks: `type_text` sees only the person's own hand.

- The check of part 1 also asks `stop_requested`, at every place in its list, and before a click once
  the pointer has arrived.
- When it says stop: no more keys, `release_all`, and `Outcome::Stopped`, as between lines.
- **Stop in AYLUL is not the person taking the mouse.** After a cancelled call the deck forgets its view
  (`hands.forget`) but does not call `taken_over`, so the next request does not ask at the door again.
  Esc twice and the person's own mouse do, as now.

**Tests:**

1. Stop in the middle of one `type`: no character after it, and the keys are let go.
2. Stop between two lines: the second does not run.
3. In `server.rs`: a client cancels a call that runs, and `Job::cancelled` becomes true.

## 3. Waiting is its own tool

- `wait` with `seconds` (1 to 30, whole) and `screenshot`, like `look`. Outside that range it is an
  error that says the range. Its hints say that it only reads.
- `Ask::Wait` in `server.rs`; the deck waits, looks up at `stop_requested` at least every 120 ms, then
  returns a view as `look` does.
- The `wait` line in `act` stays, for a pause between two lines. `LINES` says: to only wait, use the
  tool `wait`.
- `program/tests/tools.rs` expects `look`, `act` and `wait`. One test in `server.rs`: the arguments, and
  the range.

In the repository's README, the sentence that warns of the wrong window goes. The one that remains:
not tried on a real desktop yet.

## 4. Our engine cancels the call it stops waiting for

In `crates/shadows-assistant`. `run_tool` (`turn.rs`) drops the call when the turn is stopped, and
`rmcp` sends nothing for a dropped call.

- `Toolbox::call` (`tools.rs`) sends the request with `Peer::send_cancellable_request` and no timeout,
  and holds a guard with the peer and the request's id until the answer is there.
- A guard dropped before that sends `notifications/cancelled` with the id, on a task of its own.
- It holds for every tool server, not only for the plugin.
- `call_tool` also drove the rounds in which a server asks back. This client declares no way to
  answer, so such an answer becomes a failed result that says so. Everything else a call returns
  stays as it is.

**Test**, in `tests.rs`: a third tool that never answers. A turn calls it, the turn is cancelled, and the
server receives `notifications/cancelled` with the id of that call. A call that was answered sends none.

## Before the report

- In `computer/`: the four commands of the Windows check (`.github/workflows/computer.yml`), with
  `CARGO_BUILD_WARNINGS=deny`.
- In Shadows: `cargo fmt --all --check`, `cargo test -p shadows-assistant`, and
  `cargo clippy -p shadows-assistant --all-targets -- -D warnings`. CI runs the rest.

Say what ran, what failed, how many tests passed, and which copied tests changed and why.
