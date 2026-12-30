# Native (Tauri, sidecar, hook) stages

Where this side's work is now. `native-lead` keeps this file; builders read
their task here and set its status. Task shape: [`AGENTS.md`](../AGENTS.md#a-task-in-stagesmd).

## Now

N-26 is done; its look in the desktop app is left. Finished tasks are in Git: N-22 to N-25 at `b40e077b` (PR #49),
N-8 to N-21 at `ca618f89` (PR #43), N-6 and N-7 at `1a2b601`, N-1 to N-5 at `8580306`.
The desktop structure and its open questions are in
[the desktop architecture spec](specs/2026-10-26-desktop-architecture-design.md).

## Tasks

### N-26 · A page mark names the source line, and where the component is used

- Status: done. Asked for by Mohammed on 2026-12-30.
- Plan: [page marks](../../frontend/plans/2026-12-30-page-marks.md#n-26--a-mark-names-the-source-line-and-where-the-component-is-used). It is the whole design: the script, each function, limits and tests.
- Read: `docs/aylul/codebase/README.md`, the row of `marks.js`
- Touch: `apps/desktop/src-tauri/src/browser/component.js`, `marks.rs`, `address.rs`, `mod.rs`, a new `source.rs`; `apps/desktop/src-tauri/Cargo.toml` and `Cargo.lock`
- Needs: none. F-216 waits for its `used` field.
- Done when: `cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml browser::` passes, and a mark on a Vite and React 19 page gives `file:line:column` for both places.

