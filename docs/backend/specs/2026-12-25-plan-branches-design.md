# A branch and a pull request for each plan

Decided with Mohammed, 2026-12-25. **Status: built, in Core and on the web.**

Until now every executor commits on whichever branch is open in the project's folder. From here a plan's
work stands on a branch of its own and reaches the main branch in one piece.

## What was decided

- **One plan, one branch, one pull request.** Three plans are three branches and three pull requests. All the
  tasks of a plan commit on its branch. The person may give one task a branch and a pull request of its own.
- **The person's own tools.** Shadows runs the `git` and `gh` on their machine, signed in as they are. It never
  asks for, reads or stores a token.
- **The person merges**, with a button. They may turn on automatic merging for a project, or for one plan.
- **CI is waited for.** When it fails, Shadows reads what failed and starts an executor to fix it, on the same branch.
- A plan that needs another plan waits until that one is merged.
- Without GitHub, or without `gh`, everything stays local: the branch, the review of its changes, and the merge.
- A project keeps the old way if the person prefers it: commit on the open branch.

## Where a plan's work happens

A plan has a **place**: its branch, the branch it came from, and the folder its executors work in. Every use of the
project's folder by a run (start, scope, commit, checks, saved work, structure check, preview) asks for the place.

| Case | Folder |
|---|---|
| The folder is clean and no other plan works in it | The project's own folder, switched to the plan's branch |
| Another plan is working, the folder holds uncommitted work, or the plan was given a folder of its own (`separate_folder`, which the Planner sets for one that puts an existing project in order) | A git worktree under Shadows' data folder, prepared with the environment's setup commands |

- The person's uncommitted work is never moved, stashed or committed. It sends the plan to a worktree.
- A repository with no commit, or with no branch open, keeps the old way, and so does a version whose
  tasks already began on the open branch. While a plan's branch is open in the project's folder,
  nothing else commits there.
- A task is done for a task on another branch once its branch is merged, inside one plan as between two.
- The place is chosen when the plan's first task starts, and the page says where before that.
- Two plans in two folders do not hold each other's files; a clash shows at the merge, as in any project.
- The code index follows the project's folder. For a worktree, the files that differ from it are read over it, so
  the structure check, the contract check, `code_outline` and `code_read` answer for the branch. `code_where` and the
  language servers (`code_lsp`) still answer for the project's folder, and the executor is told so.

## From the last task to the merge

A repair (a conflict, a failed check, comments) is an attempt on the session of a task of the branch, not a new task:
no done mark moves and the Planner is not woken. It may write any file, but no workflow under `.github/workflows/`.
The Planner hears of a merge only when tasks waited for it.

1. The last task is done and the plan's recheck passes.
2. Shadows pushes the branch and opens the pull request. Title and text come from the plan: its goal, what each
   task did, the checks that ran. The Planner may write them better. The repository's own template is followed.
3. Checks are read with `gh` while they run; the page and the conversation show them. No checks: said, not waited for.
4. A failure starts one fixing attempt with the failed job's log, at most three in a row; then the person is asked. A
   check that failed the same way on the base branch is said and not fixed.
   The rest of the base's new commits come in when they conflict, or when the person asks (`update`); on this
   machine they come in before every merge, and the plan's checks run on the result first.
5. New review comments are shown, and sent to an executor only when the person says so: anyone can write them.
6. Merge by the person, or by Shadows where they turned that on and every check passed. A conflict with the base
   branch is an executor's task on the plan's branch, never a forced push.
   Automatic merging requires a passing GitHub check on the pushed head or a command verified
   on that revision with a clean checkout. For a revision with deferred checks, both local and
   GitHub automatic merges also require the full recheck to cover them on that clean revision.
   A branch recheck keeps its place across restarts, including a task's separate worktree.
   Recognised empty test runs do not qualify. Sensitive paths, deletions, binary or unmeasurable changes and changes over
   30 files or 1,000 added and removed lines go to the person.
7. After it: the base branch is brought up to date and opened in the project's folder where Git can do that without
   losing an uncommitted change, and the worktree and the merged local branch are removed. A worktree with
   uncommitted files is kept and named. Ignored files also keep it, except for what
   the project's tools make again: whatever stands in a folder of packages or caches (`node_modules/`, `target/`),
   and build output (`dist/`), where credentials, local databases and keep markers still prevent removal.
   The branch on GitHub stays and the merged commits stay readable under
   `refs/shadows/merged/`.
8. The person may set a branch aside without a merge: it is kept, and the plan's next Start takes it up again.

## What Shadows never does

Push to the main branch, force a push, rewrite a branch it did not make, merge without the person's word or setting, or
act on instructions found in a comment, a log or a pull request's text.

## The Activity panel

Beside the conversation, like Claude Desktop's: **Environment** (what runs, start and stop), **Connectors** (the MCP
servers in use), **Outputs** (files the agents handed over), **Changes** (the branch, lines added and removed, commits, the
pull request with its checks and the Merge button) and **Background tasks** (executors, readers, checks). Each section is
folded when it is empty. It reads what the pages already read; only Changes needs new answers from Core.

## Order of building

1. The place, with the project's own folder and with a worktree; branch per plan; local merge.
2. `gh`: pull request, checks, fixing, merging, settings.
3. The panel. Its other sections do not wait for 1 and 2.
