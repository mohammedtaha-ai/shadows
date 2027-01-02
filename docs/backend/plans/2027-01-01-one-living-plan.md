# One living plan, and knowledge that comes from it: Plan

Status: **step 1 approved by Mohammed on 2027-01-01.** Steps 2 and 3 wait until step 1 is tried
and measured on Rasid.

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
| An attempt running when a version is approved | Belongs to its own version; only done marks cross over | `check_free`, `carried_in`, `specs_in` in `core-runs/src/store/` |
| Branches | One for each plan | `core-runs/src/place.rs` |

## Step 1: the knowledge reaches the executor

1. **The brief carries the logic, briefly.** For each function a task's contract changes or uses, `task_brief`
   gives what it does, its file and lines, and the outputs it depends on. It has a size limit and says
   what it left out. The code, everyone who uses it and its whole history come from `code_where` on demand.
   The places come from the index, read before the write that admits the attempt; that write never waits for a
   language server.
2. **A changed function without a text is noticed.** The check compares the functions before and after
   the commit, in changed files as well as new ones. A shared function needs its text in the contract; a
   small helper needs one line of comment above it, which the index already reads. What is missing goes to
   the Planner with the result, before it marks the task done. It is a warning, not a refusal, worked out from
   the commits when the Planner is told: nothing is stored.
3. **The text that matches the code wins.** The record keeps, with each text, the commit and a fingerprint of the
   function's code. The answer takes the text whose fingerprint matches the function in the folder the
   executor works in. When none matches, it gives the last recorded one and says it was written for
   other code: the code changed since, or the text is of another branch.
4. **One question, one answer.** `code_where` on one function also gives its code, who uses it and its history
   of tasks.
5. **Three kinds of checks.**

   | Kind | When it runs |
   |---|---|
   | The task's own | After the task |
   | An earlier task's | After the task, only when files that check names changed since it last passed |
   | All of them | Once, before the stage is merged |

   - The Planner names a check's files in the contract. Without names they are the files of the task that owns
     it. What the check's own command names always counts. A document counts only when a check names it.
   - Lock files, build settings, migrations and shared test setup can break anything. A change to one is said in
     the notice, and the full run judges it. The Planner can ask for the full run sooner.
   - "Since it last passed" is the newest commit of the branch where the same command passed in the same folder
     with a clean checkout. Command paths include the program itself and recursive package patterns such as `./...`.
     Without one, the check runs.
   - What was left out is saved with the attempt, with the commit it last passed at. A done mark and a restart
     read that choice and never work it out again. A commit with a check left out is not enough for an
     automatic merge: the full run comes first.

Then step 1 is tried on Rasid and measured, before step 2 is built.

## Step 2: one plan that grows

6. **A task is one task in every version.** An attempt that runs while a new version is approved shows there
   as running, is closed there, and is never started again. Its checks count there too. This comes
   first: nothing else in step 2 is safe without it.
7. **A Draft no longer stops the work.** Tasks of the approved version start while the next one is being
   written. A task that the Draft changes waits, and the refusal says why.
8. **Stages.** A stage has a lasting id, a title, a goal and its own state: open, checking, merged. The Planner
   adds a stage instead of a new plan; a separate plan is made only when the person asks for one.
9. **A branch for each stage,** with its own pull request, full check run and merge. A stage that needs an
   unmerged one waits for its merge. A stage that needs nothing from it starts from the main branch.
   *Accepted when:* adding stage 2 while stage 1 runs does not stop stage 1 from finishing and merging.
10. **Approve what changed.** The person sees only the new and changed tasks. Done and running
    tasks are not touched.
11. **An improvement finds its task.** When the Planner writes one, Shadows lists the tasks that touch the same
    function. Not started: the task changes. Running: the executor is told. Done: a new task in the plan,
    before the tasks that depend on it.

## Step 3: the whole of it on Rasid

12. "One open connection to each router" goes into Rasid's plan as a stage, on Sonnet, medium.

| Measure | Rasid now | Good enough |
|---|---|---|
| Functions that say what they do in the plan | 71 of 392 | every shared function the stage touches |
| Those texts against the code | not measured | a sample of 10, read by hand, all true |
| Input tokens and cost of a finished task | in `AttemptUsage`, read before the start | lower |
| Time to the first edit | in the attempts' transcripts, read before the start | lower |
| Executor calls that contain a search | 65 of 160 | lower |
| Time of checks, T3 to T10 | 82 minutes, 59 of them earlier tasks' checks | earlier checks only where their files changed |
| Breaks found only at the end of a stage | not measured | counted, each with what missed it |
| Tasks built again because a later plan or version changed them | 1 (T8) | 0 |

The tasks differ, so this is a direction and not a proof. Model and effort stay the same.

## Decisions this plan makes

- **Versions stay underneath.** The person sees one plan; the history of who changed what and why is kept.
- **Rasid's old plans stay as they are.** New stages go into one plan from now on; nothing is moved.
- **A late failure is the price of fewer checks.** A break in a file that no check names is found at the end of
  the stage, not after the task.
- **Step 1 comes first** and is useful alone. It is tried before step 2 is built.

## Not known yet

- What happens to an attempt that runs on the older version once the next one is approved. Read in the code: a
  second start is refused while the first holds its files in the same folder, but the new version does not
  show it as running, and the checks of used tasks are looked up in the attempt's own version only.
  Whether it can still be closed is not proven. Task 6 starts with a test of all three.
- Whether executors search less once the brief holds the logic. Step 3 measures it.
- A text that says something else than the code does. The fingerprint shows that code changed, not that a text
  was wrong from the start; the Planner's review of the diff stays the guard.

## Before it starts

The fixes on `claude/rasid-findings` are built and tested first, since step 1 changes the same files.
