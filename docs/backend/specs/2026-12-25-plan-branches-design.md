# A branch and a pull request for each plan

Decided with Mohammed, 2026-12-25. **Status: approved; built after existing projects.**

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
| Another plan is working, the folder holds uncommitted work, or the plan puts an existing project in order | A git worktree under Shadows' data folder, prepared with the environment's setup commands |

- The person's uncommitted work is never moved, stashed or committed. It sends the plan to a worktree.
- The place is chosen when the plan's first task starts, and the page says where before that.
- Two plans in two folders do not hold each other's files; a clash shows at the merge, as in any project.
- The code index follows the project's folder. For a worktree, the files the branch changed are read over it,
  so the structure check and `code_outline` answer for the branch.

## From the last task to the merge

1. The last task is done and the plan's recheck passes.
2. Shadows pushes the branch and opens the pull request. Title and text come from the plan: its goal, what each
   task did, the checks that ran. The Planner may write them better. The repository's own template is followed.
3. Checks are read with `gh` while they run; the page and the conversation show them. No checks: said, not waited for.
4. A failure starts one fixing attempt with the failed job's log, at most three in a row; then the person is asked. A
   check that failed the same way on the base branch is said and not fixed.
5. New review comments are shown, and sent to an executor only when the person says so: anyone can write them.
6. Merge by the person, or by Shadows where they turned that on and every check passed. A conflict with the base
   branch is an executor's task on the plan's branch, never a forced push.
7. After it: the base branch is brought up to date in the project's folder when that folder is clean, and the
   worktree and the merged local branch are removed. A worktree with uncommitted files is kept and named.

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
