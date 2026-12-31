# One living plan, and knowledge that comes from it: Plan

Status: **draft for Mohammed's review, 2027-01-01.** Nothing is built. Its tasks enter
[`../stages.md`](../stages.md) after he approves it.

**Goal:** an executor starts a task already knowing what the functions it touches do, and an
improvement found halfway enters the plan before its code is written.

**Idea:** [vision §14](../../core/vision.md). No new service and no extra model.

## What the code does today

| Part | Today | Where |
|---|---|---|
| What a function does | The task contract's `behavior`. A done mark copies it into the code record, and `code_where` answers it | `code-record/src/code_where.rs` |
| Functions without that text | Noticed only when they are top-level and in a file the task *creates*. A changed function is never noticed | `code-record/src/verify.rs` |
| Which text is the newest | Ordered by plan version, then task. Across plans, version 4 of an old plan comes before version 1 of a newer one | `code-record/src/store/lookup.rs` |
| What an executor receives | Its own contract, and the outputs of tasks it uses. Not the logic of the functions it changes | `core-plans/src/task_context.rs` |
| Changing an approved plan | A new version. As soon as it exists, even as a Draft, no task of the approved version starts | `core-plans/src/execution.rs` |
| Done tasks | Carried to the next version while their content is the same | `core-runs/src/store/marks.rs` |
| Dividing a task | Built, with its button | `web/src/app/tasks/split-dialog.tsx` |
| Checks after a task | Its own, and all checks of every task whose output it uses, whatever its commit changed | `specs_in` in `core-runs/src/store/checks.rs` |
| Branches | One for each plan | `core-runs/src/place.rs` |

## Step 1: the knowledge reaches the executor

1. **The brief carries it.** For each function a task's contract changes or uses, `task_brief` gives
   what it does, its file and lines, who uses it and the tasks that wrote it. The executor does
   not have to ask.
2. **A changed function without a text is noticed.** The check compares the functions before and after
   the commit, in changed files as well as new ones. A shared function needs its text in the contract; a
   small helper needs one line of comment above it, which the index already reads. What is missing goes to
   the Planner with the result, before it marks the task done. It is a warning, not a refusal.
3. **The newest text wins, and an old one says so.** The record keeps the order in which tasks were marked
   done, and a fingerprint of the function's code at that moment. When the code differs now, the answer says
   the text is older than the code.
4. **One question, one answer.** `code_where` on one function also gives its code and its history of tasks.
5. **An earlier check runs again only when its files changed.** After a task, Shadows runs the task's own
   checks. An earlier task's check runs again only when files it depends on changed since it last passed.
   The Planner names those files on the check. Without names they are the files of the task that owns it,
   and a document does not count. The same command on the same commit runs once. Everything runs once
   when the stage ends, and a result from that same commit is not repeated.

## Step 2: one plan that grows

6. **A Draft no longer stops the work.** Tasks of the approved version start while the next one is being
   written. A task that the Draft changes waits, and the refusal says why.
7. **Stages.** A plan's tasks stand in stages, each with a title and a goal. The Planner adds a stage
   instead of a new plan; a separate plan is made only when the person asks for one.
8. **Approve what changed.** The person sees only the new and changed tasks. Done and running
   tasks are not touched.
9. **A branch for each stage,** in place of one for the plan. Without this a plan that never ends would
   never be merged.
10. **An improvement finds its task.** When the Planner writes one, Shadows lists the tasks that touch the same
   function. Not started: the task changes. Running: the executor is told. Done: a new task in the plan,
   before the tasks that depend on it.

## Step 3: try it on Rasid

11. Put "one open connection to each router" into Rasid's plan as a stage, and run it on Sonnet, medium.

| Measure | Rasid now | Good enough |
|---|---|---|
| Functions that say what they do in the plan | 71 of 392 | every shared function the stage touches |
| Executor calls that contain a search | 65 of 160 | clearly fewer; the exact figure is set after the first task |
| Time of checks in the deployment plan | 82 minutes, 59 of them earlier tasks' checks | earlier checks only where their files changed |
| Tasks built again because a later plan changed them | 1 (T8) | 0 |

## Decisions this plan makes

- **Versions stay underneath.** The person sees one plan; the history of who changed what and why is kept.
- **Rasid's old plans stay as they are.** New stages go into one plan from now on; nothing is moved.
- **A late failure is the price of fewer checks.** A break in a file that no check names is found at the end of
  the stage, not after the task.
- **Step 1 comes first** and is useful alone. It is tried before step 2 is built.

## Not known yet

- Whether an attempt that runs on the older version can be reported and marked done after the next one is
  approved. Task 6 starts by proving it.
- Whether executors search less once the brief holds the logic. Step 3 measures it.
- A text that says something else than the code does. The fingerprint shows that code changed, not that a text
  was wrong from the start; the Planner's review of the diff stays the guard.

## Before it starts

The fixes on `claude/rasid-findings` are built and tested first, since step 1 changes the same files.
