# Desktop UI stages

Where this side's work is now. Masada keeps this file; builders read
their task here and set its status. Task shape: [`AGENTS.md`](../AGENTS.md#a-task-in-stagesmd).

## Now

The panel is UI-owned (agents and panel design §7.8); the
character side owns only the drawing. Finished tasks are in Git: U-9 and U-10 (a group
destination; the panel's "needs you" count and tone) at `9e5b9ab2` (PR #54), U-5 to U-8 at `b40e077b`
(PR #49), U-4 at `ca618f89`, U-1 and U-3 at `1a2b601`, U-2 at `c7e7bac4`, the text input,
the shared dashboard, U-W1 to U-W3 and H-2 at `8580306`.

## Tasks

### U-11 · Call the assistant from beside the character's status

- Status: done. Asked for by Mohammed on 2026-12-30. The part of `features/companion/` named here is open to this task.
- Why: a live call can be started only from the panel behind a click on the character; from the status and the message box there is no way to it.
- Where: `apps/desktop/src/features/companion/DesktopCompanion.tsx` (`callAgent` exists), `desktop.css`, the texts in `src/platform/language.ts`' source.
- A small phone button at the end of the status row ("Ready"), there whether the message box is open or closed. One press calls the bound assistant through `callAgent`; the status itself still opens and closes the message box. The two are separate buttons, each reached by keyboard, with a name in the three languages.
- During a call nothing changes: `LiveControls` takes the whole row, so the button is gone.
- Without a bound assistant it is not a dead button: it leads to choosing one, as the message box does.
- The phone is the one `LiveControls` draws; share it, do not copy it. The row keeps its width and height, and the status text stays centred and is cut before it reaches the button.
- Test what the row decides: one press asks for one call; no button in a call; no call without an assistant.
- Look at it in a browser: idle, message box open, waiting, in a call, no assistant, in English and Arabic.
