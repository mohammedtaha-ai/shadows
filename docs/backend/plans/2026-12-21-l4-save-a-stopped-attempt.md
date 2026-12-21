# L4 · A stopped or cut attempt's work is saved and put back: Plan

Status: **proposed**, waiting for Mohammed's approval. When approved, its tasks enter
`docs/backend/stages.md` (B-321 to B-324) and `docs/frontend/stages.md` (F-200). Revised on
2026-12-21 after reading it against the code: when the work is put back, which lock a save takes,
what a Stop waits for, and what the person sees.

**Decision behind it:** L4 in [the live-run fixes plan](2026-12-21-live-run-fixes.md) §3, decided
by Mohammed on 2026-12-21: option (b). An attempt's uncommitted files are put aside when it
stops or is cut, and put back when its task starts again. Stop asks for confirmation.

**Source:** [the Nabd live run findings](../../evidence/2026-12-21-nabd-live-run.md):
- F43: Stop with one click left T5's 3 modified files and 1 new file uncommitted in the
  shared folder.
- F44: while they sat there, T6's and T7's checks read "inconclusive", and the Planner ran
  them itself.
- F46: the 5-hour limit cut T7 and left 5 frontend files uncommitted. Nothing resumed it.

**Goal:**
- An attempt that ends without a commit leaves the project folder as its last commit left it.
- The other tasks' checks are judged on clean files.
- When the task starts again, its executor finds its own earlier work in place and is told so.
- The person confirms a Stop and is told what happens to the files.

## What the code does today

- **How an attempt ends without a commit** (owner `Runs`, `crates/core-runs`):
  - Stop: `stop.rs`, state `Stopped`.
  - A failed start: `start.rs:298`, state `Failed`.
  - A turn that ended in error, such as the limit: `watch.rs`, `Failed` or `Stopped`.
  - A daemon that died mid-turn: `recover.rs` and `store/recover.rs`, state `Interrupted`.
- **Every ending but recovery** goes through `Runs::release` / `release_locked`. That closes
  the session, so nothing can write any more, and then frees the attempt's scope.
- **Recovery** frees the scopes in its store write (`settle_running`), with no session to close.
- **Leftover files:** a check reads the project's dirty files (`Git::changed`). It is
  inconclusive when any dirty file falls inside any attempt's writes (`store/checks.rs`
  `attempt_writes`, every attempt of the project), and it reports "uncommitted changes inside
  another attempt's writes" (`checks.rs` ~534).
- **Who knows what an attempt may write:** its contract's writes (`store.writes(&attempt)`, one
  `Scope`). An attempt's own files are the dirty paths its scope admits.
- **A restart already carries on from leftovers:** `start.rs::checks` lets a task start over
  dirty files inside its writes when an earlier attempt of the task ended without a commit. It
  finds that attempt with `store.last_ended` over every version of the plan. The brief then
  names that attempt and its files (`leftovers.rs`:
  `a_start_after_a_stopped_attempt_continues_from_its_files`). What is missing is that, until the
  restart, the files sit in the shared folder and spoil every other task's checks.
- **`checks` also answers reads:** `ready.rs::start_answer` calls it to say whether a task may
  start, "without writing". Nothing that changes the folder may run inside it.
- **The project's check lock is `checking_lock`** (`checks.rs`). `hold_checks` only records who
  holds it, for display. A confirmation or a recheck keeps the lock for all its commands, so
  whoever waits for it can wait as long as a whole test suite.
- **A held scope is exclusive:** `begin_attempt` refuses a task whose writes may overlap those of
  any unreleased attempt of the project (`check_free`).
- **`release` can run twice for one attempt:** Stop calls it, and so does the ended turn's watch.

## Global constraints

- Start at `crates/shadows-core/src/app.rs`. Every owner here is `Runs` (`core-runs`): its
  `git.rs` (git as a library: we run `git`, we write no object format), its store and contract;
  and the web's `tasks/` folder. No new service and no second way in.
- A new operation is one method on `Runs`, with its line in `crates/core-runs/contract.yaml` in
  the same commit. The owner spec is `docs/backend/specs/2026-11-08-executors-design.md` (the
  executors spec), amended in place. Existing leftover and stop tests live in
  `crates/shadows-core/tests/runs_attempts/leftovers.rs` and `stops.rs`; new ones go beside
  them.
- Never touch the person's own git state: no `git stash` (the stash list is the person's), no
  change to HEAD or any branch. In the index, only the attempt's own paths return to HEAD (the
  executor may have staged them); every other entry stays. The saved work lives under Shadows' own
  ref namespace, `refs/shadows/saved/<attempt id>`.
- Only the attempt's own files: dirty paths that its writes admit. A dirty path outside its
  writes (the person's, or another attempt's) is never touched.
- **A known limit:** an edit the person makes inside the attempt's writes while it runs cannot be
  told apart from the executor's. It is saved and put back with the rest, never lost. The Stop
  dialog says so.
- A save and a restore are Shadows' own writes. Each runs under `Codebase::hold_claiming` for the
  paths it touches, so no Planner is asked to explain them (the defect F10 and F30 describe).
- Rust lines stay within 100 characters; comments say why, never history.
- A new migration is added to `crates/core-db/tests/fixtures/base_migrations.sha384` and
  `migration_checksums.rs` in the same commit.
- A change to a served type or route regenerates `api/openapi.json`. A new served enum value is
  a breaking change for CI's oasdiff step: either avoid it or raise `API` in
  `crates/shadows-http/src/version.rs` in the same commit.
- Per-task checks: `cargo test -p core-runs`, the named test files, the contract tests and
  `cargo test -p shadows --test architecture --test codemap`. The full gate runs once before the
  PR. A live check ends each behaviour task.

## Order

B-321 (save) → B-322 (put back) → B-323 (recovery) → B-324 (tell the agents) → F-200 (Stop
confirmation and the saved files). All ship in one PR: a save without its restore would hide work.

Mohammed's approval of this plan also accepts the shared request for the served change below
(`Attempt.saved`); no separate file in `docs/shared/requests/`.

---

## Backend

### B-321 · An attempt that ends without a commit has its own files saved (F43, F44, F46)

**Change:**
- `Git::save_paths(&self, paths: &[String], message: &str) -> Result<Option<SavedWork>, String>`
  in `git.rs`. With a temporary index (`GIT_INDEX_FILE` in a temp file, so the person's index is
  never touched), it reads HEAD's tree, stages exactly `paths` (modified, new, and deleted: `git
  add -A -- <paths>`), writes a tree, and commits it with HEAD as parent (`git commit-tree`). Then
  `git update-ref refs/shadows/saved/<id> <sha>`. Only once the ref is written does it put each
  path back as HEAD has it: `git restore --source=HEAD --staged --worktree -- <paths HEAD has>`; a
  new file is unstaged and removed. It answers the commit and the paths, or `None` when no path is
  dirty. Git runs only through `Git`; `Git::run` gains a way to set the temporary index.
- `Runs::save_leftovers(attempt)` (new, `crates/core-runs/src/saved.rs`):
  - It runs only for an attempt with no commit, after its session is closed.
  - It takes the dirty paths (`Git::changed`) its writes admit and calls `save_paths`.
  - It records them in `run_attempt_saved (attempt_id PK, commit_sha, paths_json, saved_at,
    restored_at NULL, restored_by NULL)`, migration `0104_attempt_saved.sql`, owned by Runs.
- **When it runs:** after `release_locked` has closed the session, and before the scope is freed.
  Every ending but recovery passes there.
  - An attempt with a commit, or with no dirty path of its own, frees its scope at once, as today.
  - Otherwise a background pass takes `checking_lock`, saves, then frees the scope. **Stop does not
    wait for it:** the session is closed and Stop answers, while a check that is running finishes.
    Until the save ends the scope stays held, so no other attempt can write those paths, and a
    Start of the task answers `TaskBusy` as it does today.
  - The pass does not hold the thread's message lock while it waits for `checking_lock`.
- **Once per attempt:** under the lock, the pass reads the attempt again and does nothing when its
  scope is already free. A second `release` must never save a later attempt's files.
- **A failure to save** is logged, leaves the files as they are (today's behaviour) and still frees
  the scope. If the ref was not written, no file has been changed.
- **What is served:** the attempt read gains `saved: { paths, saved_at, restored_at } | null`. The
  row stays after a restore, so the page can say either. This task regenerates `api/openapi.json`.

**Tests (`crates/shadows-core/tests/runs_attempts/saved_work.rs`, new, registered in
`runs_attempts.rs`):**
- `a_stopped_attempt_saves_only_its_own_files`: an attempt writing `src/**` leaves a modified,
  a new and a deleted file in `src/`, and the person has a dirty `notes.md`. After Stop,
  `git status` shows only `notes.md`. The ref `refs/shadows/saved/<id>` holds the three changes,
  and the row lists them. The person's stash list, index and HEAD are unchanged.
- `a_failed_turn_saves_its_files_too`: a fake-acp turn that ends in error, via the watch path.
- `another_tasks_check_is_judged_on_a_clean_folder`: after T5 stops with leftovers, T6's check
  passes instead of reading "inconclusive".
- `a_committed_attempt_saves_nothing`.
- `stop_answers_while_a_check_holds_the_lock`: with another task's slow check running, Stop answers
  before that check ends; the scope is held until the files are saved, then free.
- `a_second_release_saves_nothing`: Stop and the watch both release; there is one save, and a new
  attempt's files are left alone.
- `staged_files_are_saved_and_unstaged`: the executor ran `git add` before the Stop; the person's
  own staged file stays staged.
- `a_failed_save_leaves_the_files`: the ref cannot be written; the files are unchanged and the
  scope is freed.
- `a_save_asks_no_planner_for_a_note`: the save and the restore raise no project change.

**Docs:** the `core-runs` contract (`save_leftovers`, `release_locked`'s step, the attempt read's
`saved`, the table in `owns_tables`); the executors spec (a new rule on an attempt's leftovers); the code map row for
`saved.rs`; `core-db`'s contract and migration catalog.

### B-322 · The task's next attempt gets its saved work back (F43, F46)

**Change:**
- `Runs::restore_saved(attempt)` runs in `start`, after `begin_attempt` has admitted the attempt
  and before `run_turn` opens its session. A refused Start (a missing input, an overlap, no
  executor chosen) therefore changes no file, and the new attempt already holds the scope.
  - It takes the newest unrestored save of the task, over every version of the plan, the same
    way `last_ended` finds the ended attempt.
  - It puts the save back with `git restore --source=<sha> --worktree -- <paths>`, plus a delete
    for paths the save deleted. Not `git checkout <sha> -- <paths>`: that also stages them.
  - It does so only while every one of those paths is clean in the folder and is the same at HEAD
    as in the save's parent commit. The paths are checked first, so it is all or nothing.
  - It does not wait for `checking_lock`: the executor's turn starts right after and overlaps a
    running check exactly as a Start does today.
- **The brief:** `checks` finds a clean folder, so the list of files and the earlier attempt's
  number come from the save, and `first_prompt` takes them as it takes leftovers today.
- **A start that then fails** (its session does not open) goes through `release`, which saves the
  files again under the new attempt. Nothing stays behind in the folder.
- **On a clash** (a path dirty or committed since the save), or a restore git refuses, nothing is
  put back and the row stays unrestored. The start goes on, and the brief gets one more line: the
  paths and how to read the save (`git show <sha>:<path>`).
- **On success** the row records `restored_at` and `restored_by`, and the ref is deleted.
- **The existing behaviour stays:** a start over leftovers that were never saved (a save that
  failed, or a folder left by an older Shadows) still continues as today.
- **A replayed Start** answers the first attempt and restores nothing.

**Tests (`saved_work.rs`):**
- `the_next_attempt_finds_its_saved_files_in_place`: the files are back, and the brief names
  attempt 1 and the files, as `leftovers.rs` checks today.
- `a_clash_leaves_the_save_and_says_so`: a path committed since the save.
- `a_carried_task_in_a_new_version_gets_the_save`: B-311's lineage, through the plan's versions.
- `reading_a_task_puts_nothing_back`: `Runs::task` answers `start.allowed`, and the folder and the
  row are unchanged.
- `a_refused_start_puts_nothing_back`: a missing input refuses the Start; the folder stays clean and
  the save stays unrestored.
- `a_start_whose_session_fails_saves_the_files_again`.
- `leftovers.rs`: a case whose files are now saved at the end asserts the save; the case of files
  that were never saved stays green.

**Docs:** contract (`restore_saved`, `start`) and executors spec.

### B-323 · Recovery saves what a dead daemon's attempts left (F46)

**Change:**
- `settle_running` frees every scope but a committed attempt's in its startup write. It keeps the
  scope of each unreleased attempt with no commit instead. That covers the ones it marks
  `Interrupted`, and one that ended while its save was still waiting when the daemon stopped.
- The spawned recovery pass then runs B-321's save for each, before the notices and the checks, and
  frees the scope. Startup does not wait on git. Freeing first would let a new attempt start and
  have its files saved as the old one's.
- Two of them cannot admit the same path: held scopes are exclusive (`check_free`).
- A project whose folder is gone or is not a git repository saves nothing and frees the scope.
- A daemon that died between the ref and the row leaves a ref with no row. The pass finds
  `refs/shadows/saved/<attempt id>` for the attempt and records it instead of saving again; the
  paths are the difference between that commit and its parent. It then finishes putting them back
  to HEAD, only where the file still equals the save.

**Tests:**
- `recovery_saves_an_interrupted_attempts_files`.
- `recovery_finishes_a_save_the_last_daemon_did_not`: an attempt already `Stopped`, unreleased.
- `recovery_records_a_ref_with_no_row`.
- `a_start_during_recovery_waits_for_the_save`: it answers `TaskBusy`, then starts and gets the
  files back.
- `a_missing_folder_frees_the_scope`.

**Docs:** contract (`recover`, `settle_running`) and executors spec.

### B-324 · The executor and the Planner are told

**Change:**
- **The Planner's notice** for a stopped, failed or interrupted attempt (`notify.rs`) adds one
  line: "Its uncommitted files (N) were set aside and will be put back when T<n> starts again."
  The notice is resolved after the save ended, so the line says what happened: with nothing saved
  it is left out, and after a failed save the notice names the files left in the folder, as today
  (`left_files`). A notice still owed when the daemon stops is sent by recovery, as today.
- **An external author** waiting in `task_wait` reads the same line.
- **The restarted executor's brief** already names the earlier attempt and its files when
  they are back in place (B-322 relies on it). Only B-322's clash line is new.
- **Prompts:** `core-harness`'s executor prompt has no change. The brief carries it.

**Tests:** notify and brief tests in `crates/shadows-core/tests/runs_attempts/` assert the
lines.

**Docs:** contract and executors spec.

---

## Web

### F-200 · Stop asks first and says what happens to the files (F43)

**Change:**
- The task page's Stop (`web/src/app/tasks/task-header.tsx`, `onStop`) opens a `ConfirmPanel`
  dialog (`app/confirm-panel.tsx`):
  - Question: "Stop T<n>?"
  - Description: "The executor stops now. Its uncommitted files are set aside, and put back when
    you start T<n> again. Edits you made to the same files while it ran are set aside with them."
  - Buttons: "Stop" and "Keep running".
- The conversation dock's Stop (`conversation/dock-executors.tsx`, `background-tasks.tsx`) gets
  the same dialog for an executor attempt. The Planner's own Stop (`use-stop.ts`) is not an
  attempt and stays one click.
- The task page always shows an ended attempt's saved work, from `Attempt.saved`:
  - Not yet put back: "Saved: <N> files", which opens to the list of paths, with "Put back when you
    start T<n> again."
  - Put back: "<N> files put back", without the promise.
  - `null`: nothing.

**Touch:** `web/src/app/tasks/task-header.tsx`, `task-page.tsx`, their tests,
`web/src/app/conversation/background-tasks.tsx` and its test, the `tasks` and `conversation`
contracts.
`web/src/api/schema.d.ts` is regenerated here (`npm run gen:api`).
**Needs:** B-321 (`Attempt.saved`), B-322 (`restored_at`).

**Tests:**
- Stop opens the dialog, and "Keep running" sends nothing.
- "Stop" sends one `POST …/stop`.
- The dock's executor Stop asks too.
- The Planner's Stop does not.
- An attempt with saved files lists them; one whose files were put back says so; one with none
  shows nothing.

---

## Not in this plan

- A worktree per attempt (option (a)), for truly parallel executors. Mohammed chose (b).
- Resuming a cut task by itself when the limit resets (F46's second half). That wakes the
  Planner. L1 takes it as a "Continue" button the person presses, never by itself.
- Restoring or discarding a save without starting its task. The page lists the files, and the ref
  keeps them until the task starts again.
- Saving a person's own dirty files outside the attempt's writes. They are never touched.
