# Work modes: isolated, autonomous, direct

- Date: 2026-12-25
- Status: approved in direction by Rashad for this branch only. **Not reviewed by Mohammed**, whose
  D3 (one shared folder) and roadmap Stage 8 it changes. Review both before any merge.
- Changes: `docs/backend/specs/2026-11-08-executors-design.md` D3, §6, §7; `docs/core/roadmap.md` Stage 8.

## 1. What the person gets

An agent that carries out work does it in a folder of its own. The person looks at the result, steps
in, sends it back, takes it over, accepts it or rejects it. Nothing the person typed is ever lost.

| Mode | Where the agent writes | How the result reaches the person's folder |
|---|---|---|
| **Isolated** (default) | A Git worktree made for this work | The person accepts it |
| **Autonomous** | The same worktree | Shadows applies it by itself, only when every rule of a policy the person wrote earlier holds; otherwise it waits like Isolated |
| **Direct** | The person's own folder | It is already there. Only under a named permission, for one agent and one scope, that the person can withdraw |

**What a worktree does not isolate:** ports, databases, services, secrets the agent can read, and any
path a shell command names. The page never says "isolated" alone: it says the *files* are separate.

## 2. Words

- **Work**: one task run (Start, its additions, its checks, the person's own edits to it). One work has
  one workspace, whoever takes turns in it. Two independent works have two.
- **Workspace**: the worktree and branch of one work. Owned by Runs, as all of Git is.
- **Base**: the commit a workspace starts from.
- **Apply**: bring a workspace's result into the branch the person has checked out.

## 3. Rules

1. **Default is Isolated**, for old projects too. An attempt that was running when this shipped keeps
   the mode it was started in (`direct`, recorded on its row).
2. **No silent fallback.** When a workspace cannot be made (no Git repository, no commit yet, disk full,
   a path too long), Start refuses and says why. It never writes in the person's folder instead.
3. **The base is the project's HEAD plus the finished work it stands on**: the accepted or still
   waiting results of the tasks it `needs` (transitively), and of done tasks whose `writes` meet its own.
   When those results conflict with each other, Start refuses and names them.
4. **Uncommitted edits in the person's folder are not in the base.** Start does not refuse for them; it
   reports the files inside the task's `writes` that the agent will not see.
5. **One writer at a time in a workspace.** Two works never share one. The refusal of overlapping
   `writes` between running tasks stays: it is the cheapest conflict to avoid.
6. **Stop leaves the files where they are,** in the workspace. The person's folder is not touched. The
   next Start of the same task continues in the same workspace.
7. **Who wrote it is recorded.** When an agent stops, what it left uncommitted is committed on the
   workspace branch under the agent's name. Anything uncommitted there afterwards is the person's, and is
   committed under the person's name before the next agent turn or an apply.
   **A work the person takes over is theirs to finish** (decided 2026-12-25): "This is ready" makes the last
   commit of its branch the result, their uncommitted edits in it under their name, and names what Git ignores.
   Ready is not done and proves nothing: its checks run when it is accepted, as on any result. Sending it back
   or taking it over again opens it again with nothing lost.
8. **Accepting takes what the work stands on.** The answer names every task that comes with it before the
   person confirms.
9. **Applying is prepared aside.** The merge is made in a throwaway worktree at the project's HEAD. A
   conflict changes nothing and names the files. The combined tree gets **fresh checks**, unless it is
   byte for byte the tree that was already checked. Only then does the person's branch move, by
   fast-forward to the prepared merge. **The person alone may take it over checks that did not pass, could
   not run or proved nothing** (decided 2026-12-25): their word names that very run and its combined commit,
   with a reason in one line, and is refused once the commit or the newest run is another. The reason, the time
   and the names of the checks go into the commit and stay on the work; it reads as accepted over them for good,
   never as proved. No agent, no policy and no setting can say it. When the person has uncommitted edits to a file it changes, Git
   refuses, nothing moves, and the files are named.
   **A conflict is settled in the work's own folder** (decided 2026-12-25). When a work goes on, sent back or
   taken over, and changes the same lines as the person's branch, Shadows brings that branch into it: one commit
   that holds both versions, with Git's marks between them, and names the files. The work begins at the person's
   commit since, so nothing of theirs is called the agent's. No result is taken while one of those marks is
   left. A file Git cannot mark, such as an image or one that a side deleted, is as the person has it, and the
   work's own version is named beside it. When the two combine, nothing is brought in: the checks run on the
   combined files all the same.
10. **An applied result can be undone** with one revert commit, under the same protection of uncommitted
    edits.
11. **Rejecting deletes nothing.** The workspace stays until the person deletes it. Rejecting a work others
    stand on names them and needs the person to include them. Deleting first stores uncommitted files in a
    commit under `refs/shadows/kept/…`, says how many files and commits it held, and then removes the folder.
12. **Direct needs a permission** that names the project, the agent (one task, or one conversation), the
    paths, and when it ends (this work, or a time). Only the person gives it. It is never inherited from a
    project setting, never survives its end, and is listed and withdrawn in one place. Withdrawing it while
    the agent works stops the agent.
13. **Autonomous needs a policy.** No policy, an incomplete one, a check that did not pass, no checks at all,
    a path the policy calls sensitive, a size over its limit, a conflict, the person's uncommitted edits
    in the way, or a file its agent's own edits changed outside its folder: the result waits for the person,
    with the reason written on it.
14. **Settings: the closest one wins, the stricter one when in doubt.** Task, then role, then project, then the
    default. A value that cannot be read, or a policy that no longer parses, counts as Isolated. The effective
    mode is always shown with where it came from.
15. **A changed setting affects the next Start,** never a running work, except withdrawing Direct (12).
16. **Shadows never pushes, never deploys, and never merges anywhere but the project's local branch.**

17. **The folder of a work is recorded, never guessed.** Every reader of an executor's folder (its session, its
    code tools, its environment setup, its checks, its transcript, relative paths in its tool calls) asks for the
    folder of that work. One that still used the project's folder would silently show or change the person's files.
18. **Workspaces live outside the project,** in Shadows' data folder, under short names, so the project's watcher,
    search and Git status never see them.

## 4. States of a workspace

```text
open ──agent or person works──► ready ──► applying ──► applied ──► undone
  ▲                               │          │
  └───── sent back ◄──────────────┤          └─ conflict / checks failed / person's edits in the way
                                  ▼                 └──► ready, with the reason
                               rejected ──► deleted
```

`applying` is written before the person's branch moves and names the prepared commit. After a crash, recovery
reads the branch: when it holds that commit the work is `applied`, otherwise it is `ready` again. A prepared
commit has a name in the person's Git only for those seconds. Bringing their branch into a work is written on
its row the same way, and read from the work's own branch.

### Applying without losing anything

Measured on Git 2.56.1 for Windows, 2026-12-25, in throwaway repositories. Each line is a test of the service.

| What Git does | What Shadows does |
|---|---|
| `merge --ff-only` keeps an uncommitted edit to a file the merge does not touch, and refuses when it touches it | Relies on it, and names the files |
| It **overwrites an ignored file** (`.env`) with no word when the result holds one | Always passes `--no-overwrite-ignore`; then Git refuses |
| When another program holds a file open, it stops **half way**: some files are changed, the branch is not, and the next try is refused as "your local changes" | Before: opens each file it will change, for writing, and names the ones that are held. After a failure: puts back every file of the merge whose content is now the merge's own and that was unedited before; it never touches another |
| `worktree remove` refuses a folder with uncommitted files | Commits them under `refs/shadows/kept/…` first, then removes |
| A repository with no commit cannot have a worktree | Refuses Start and says so |
| Two worktrees cannot hold one branch | Every workspace has its own branch, `shadows/<work>` |
| `merge-tree --write-tree` merges without a folder and lists conflicts | Conflicts are found before any folder is made |

## 5. What stays as it was

- Tasks, versions, `needs`, the Planner's judgment, additions, checks, the write boundary on the reported commit.
- Independent tasks running at the same time, with no question to the person between them. A dependent task does
  not wait for the person's acceptance: it is built on the waiting result (rule 3).
- The Planner's done mark says the task is right. The person's acceptance says it may enter their folder. They
  are two facts and are shown as two.
