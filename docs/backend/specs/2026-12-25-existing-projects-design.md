# Bringing an existing project into Shadows

Mohammed's idea, 2026-12-25. **Status: approved by him the same day. Core is built (`crates/project-intake`); the page, and a
branch of its own for the restructuring, are not.**

Most people arrive with a project that already works, and often one that is badly divided. Shadows takes it
in before any new task: it learns the project, records what is there, and, if the person wants, puts it in
order.

## What the person sees

1. They add the folder. Shadows indexes it and sees code that no plan of its own made. The Planner says so
   and offers to take the project in, with the size: files, languages, and roughly how much of their limit
   the reading will use.
2. **Reading, always, and it changes nothing.** The survey (folders, what they define, who uses whom) comes
   from the index without a model. Reader agents then each take one area and answer only what the index
   cannot: what the product is for, the flows, the tables, the screens, the technologies, what is tested,
   what is broken or risky.
3. **The report**, in the conversation and as a page: what this project is, how it is divided, what is good,
   what is wrong with examples, and which structure fits it. The structure follows the project's framework:
   a Laravel project is measured against Laravel, not against Full.
4. **The person chooses:**
   - **Keep it as it is.** Its own structure is saved and followed from now on.
   - **Order for new work only.** The chosen structure holds for new code; the old code's violations are
     listed and shrink when tasks touch them.
   - **Put all of it in order.** Shadows restructures it (below).
5. What was read is recorded: vision, map, technologies, tables, screens, flows, decisions the code shows,
   the environment's commands, and what already works as finished outcomes. The person corrects and approves.
   No past task is invented.

## Putting it in order, safely

- On its own branch, in a working copy of its own. The person's branch is not touched until they merge.
- One area at a time, as an ordinary plan the person approves, run by executors.
- Moves and renames only. Behaviour does not change; anything that needs a change of behaviour is written
  down for later.
- Before an area moves, its behaviour is held by tests: those it has, and short ones written for the parts
  that matter most. The same checks run before and after each step, and a step that fails is taken back.
- The layer check says how much is left; the person sees the number fall and may stop after any area with a
  project that works.

## Rules

- Nothing new is planned in the project until the reading is recorded or the person skips it.
- Secret files are never read. A project without git gets it first, with the person's yes.
- Reading can stop and go on later; what is recorded stays.
- The choice of structure is open until the first task starts, the restructuring's tasks included.

## What exists already

The index and survey, structures and the layer check, exceptions, identity, elements and the analysis page,
`environment_save`'s suggestion from the project's files, task splitting, and saved work on a stop. New: the
"this project is not known yet" state, the reader agents and their report, a finished outcome recorded from
code, a plan that runs in its own working copy, and the page.
