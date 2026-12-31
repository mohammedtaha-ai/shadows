# Shadows Computer, step 1: the code moves in

For the builder. The why is in the
[design, part 3](../specs/2026-12-31-computer-plugin-and-auto-review-design.md#part-3-the-computer-plugin).
This step changes no behaviour except the names and the three things under "Left out".

- **Work in:** `E:/Globalprojects/shadows-plugins`, branch `feat/computer`, folder `computer/`.
- **Take from:** `F:/projects_frok/wingmode` at commit `84b32f2`, by `git archive`, never from its
  working folder. Change nothing there.
- **Commits:** the four below, in order, each building. Stage by name. No push.
- **Stop and report** when a copied test fails before you changed anything, when a file named here
  is not there, or when drive E has less than 8 GB free.

## 1. The code, unchanged

Into `computer/`:

| From | To |
|---|---|
| `crates/wingmode-{a11y,agent,capture,config,core,flightlog,input,mcp,models,overlay,safety,theme,vision}` | `crates/`, same names |
| `.cargo/config.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `deny.toml`, `.gitattributes`, `Cargo.lock`, `LICENSE-APACHE`, `LICENSE-MIT`, `TRADEMARKS.md` | the same place |
| `Cargo.toml` | the same, without `wingmode-voice` and `wingmode-doctor`, and without `[workspace.dependencies]` and profiles that only they or the app used |

The crates keep their names, so a fix from Wingmode still applies as a patch. Write `NOTICE`: based on
Wingmode, its address, the commit, its two licences, the fonts and their licence, and what we changed.

The copied lockfile still names what was left out, so `--locked` fails at first. Shorten it once, for
Windows only (without the filter it asks for packages of other systems and fails offline):

```powershell
cargo metadata --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc
```

Then compare it with the original: 281 packages are gone, none is new, and no version changed.

Done when: that holds, and `cargo test --workspace --locked` passes.

## 2. The program

`program/`, a binary `shadows-computer` with one command: `serve [--monitor <id>]`.

- From `apps/wingmode-cli/src`: `deck/mod.rs`, `deck/person.rs`, `serve` of `cmd/mcp.rs`, and `init`
  and `tree` of `platform.rs`. Nothing else of the command line.
- **The lockfile again:** put the original `Cargo.lock` of `84b32f2` back, then run the same command.
  From the shortened one, eight packages come back in newer versions; from the original, the only
  new entry is `shadows-computer`. Both were tried on 2026-12-31.
- Logs go to standard error only: standard output is the protocol.
- **Left out for now:** the `fly` tool. Remove it from `tools()`, `ask()`, `INSTRUCTIONS` and `Ask`
  in `wingmode-mcp/src/server.rs`, and from the deck. The loop in `wingmode-agent` stays, unused,
  for the fast pilot (task 4).
- **Left out:** `setup.rs` of `wingmode-mcp`, which explains how to add Wingmode to other programs.
- Not on Windows: it says that it runs on Windows only, and ends with a failure.

Done when: a client that starts `shadows-computer serve` lists `look` and `act` and no other tool.
One test does this against the built program, without touching the screen.

## 3. Our name

A person or a model never reads "Wingmode" except in the notices.

| Where | Becomes |
|---|---|
| Sentences in `wingmode-safety`, `-agent`, `-input`, `-mcp`, `-overlay` and the deck | "Shadows Computer" |
| The server's name and title (`server.rs`) | `shadows-computer`, "Shadows Computer" |
| `paths.rs`: the folders; `WINGMODE_DATA_DIR`, `WINGMODE_CONFIG_DIR` | `Shadows Computer`; `SHADOWS_COMPUTER_DATA_DIR`, `SHADOWS_COMPUTER_CONFIG_DIR` |
| `secrets.rs`: `wingmode:` in Windows' credentials | `shadows-computer:` |
| `wingmode-overlay/src/mark.rs` (Wingmode's logo, two darts) and `wingmode-overlay/examples/` | Deleted: only its app and its brand files used them. The ring with a cursor in `island/mark.rs` stays |
| Window classes and titles in `wingmode-overlay` | `ShadowsComputer…` |
| `OWN_APPS` in `lists.rs` | Add `shadows-computer.exe`; keep the three that are there |

- **Keep** the lock `Local\Wingmode.Controls`: it stops this program and an installed Wingmode from
  moving the mouse at the same time. Say so in a comment.
- Internal names (crates, threads, types) stay.
- Old settings are not moved over.

Done when: `git grep -i wingmode` in `computer/`, without crate names, `NOTICE`, licences,
`TRADEMARKS.md` and that lock, finds nothing a person or a model reads.

## 4. Checks

`.github/workflows/computer.yml`, on every pull request and on `main`, `contents: read`:

- **Computer (Windows):** in `computer/`: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked`, `cargo test --workspace --locked`,
  `cargo build --release --locked -p shadows-computer`, and the program kept as an artifact.
- **Computer (libraries):** `cargo deny check` in `computer/`.
- No path filter: a required check that does not run would block every other pull request.

In the repository's README, the plugin's State becomes "in development", with how to build it.

## Before the report

Run once, from `computer/`: the four commands of the Windows check. Say what ran, what failed, how
many tests passed, the program's size, and which copied tests were removed and why.

## Not in this step

Nobody gives this program to AYLUL yet, and nobody runs `act` on a real desktop with it: it still types
into whatever window is in front, and Stop does not reach it. Both are task 2, before the first use.
