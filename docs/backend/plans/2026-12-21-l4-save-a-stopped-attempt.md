# L4 · A stopped or cut attempt's work is saved and put back: Plan

Status: **proposed**, waiting for Mohammed's approval. When approved, its tasks enter
`docs/backend/stages.md` (B-321 to B-326) and `docs/frontend/stages.md` (F-200, F-201). Revised
four times on 2026-12-21:
- after reading it against the code: when the work is put back, which lock a save takes, what a
  Stop waits for, and what the person sees;
- after Mohammed's conversation with Codex: the staged copy, the task's identity between
  versions, a daemon that dies during a restore, and which attempt each file belongs to;
- after Codex's review of that version: a clash waits for the person, a save that failed is
  recorded, and a file nobody is known to have changed is not credited to a task;
- after Codex's second review, which stands in for the leads' review (Mohammed): a restore that
  fails halfway is undone at once, and what is staged is compared apart from the folder.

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
- Shadows knows, for every attempt, which files it may write and which it changed, added or
  deleted, and names the task that left a file (Mohammed, 2026-12-21).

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
- **A check that meets another attempt's files does not run.** `run_check` answers "inconclusive"
  at once, and says "another attempt's writes" without naming the task: `attempt_writes` reads
  the patterns alone.
- **A task's number is not its identity.** `last_ended` matches the number in every version of the
  plan, while v2's T5 can be another task. `Plans::task_lineage_in` answers the recorded
  ancestry, and the done marks already follow it (`carried_in`).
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
  change to HEAD or any branch. In the index, only the attempt's own paths change (the executor
  may have staged them): a save returns them to HEAD, a restore stages again what was staged.
  Every other entry stays. The saved work lives under Shadows' own
  ref namespace, `refs/shadows/saved/<attempt id>`.
- Only the attempt's own files: dirty paths that its writes admit. A dirty path outside its
  writes (the person's, or another attempt's) is never touched.
- **A known limit:** an edit the person makes inside the attempt's writes while it runs cannot be
  told apart from the executor's. It is saved and put back with the rest. The Stop dialog says so.
  For the same reason Shadows says which attempt's writes a file is in, never who typed a change.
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
confirmation and the saved files). B-325 (an attempt's files) needs B-321, and F-201 needs B-325.
B-326 (name the owner) needs only B-321. All ship in one PR: a save without its restore would hide
work.

Mohammed's approval of this plan also accepts the shared request for the served changes below
(`Attempt.saved` and B-325's read); no separate file in `docs/shared/requests/`.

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
- **The staged copy is kept too.** An executor can `git add` a file and then edit it again, so the
  index holds one content and the folder another. When any of `paths` is staged with content that
  differs from HEAD's, `save_paths` first writes those index entries (`git ls-files -s`) as their
  own tree and commit, and makes it the saved commit's second parent, as `git stash` does. The
  first parent is always HEAD.
- `Runs::save_leftovers(attempt)` (new, `crates/core-runs/src/saved.rs`):
  - It runs only for an attempt with no commit, after its session is closed.
  - It takes the dirty paths (`Git::changed`) its writes admit and calls `save_paths`.
  - It records them in `run_attempt_saved`, one row per attempt, migration
    `0104_attempt_saved.sql`, owned by Runs: `attempt_id` (PK), `commit_sha` (null when the save
    failed), `files_json`, `saved_at`, `restoring_by`, `restored_at`, `restored_by`, `skipped_by`.
  - Each entry of `files_json` is a path, what happened to it (modified, added, deleted), the hash
    of its content in the folder (`Git::hash`; none for a deleted file) and the hash of its staged
    content (`git ls-files -s`; none when nothing is staged). A file is unchanged since only when
    **both** are the same: a new `git add` can change the index and leave the folder as it was.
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
  the scope. If the ref was not written, no file has been changed. The row is written all the same,
  with no `commit_sha`: the files the attempt left and their hashes. B-325 lists them, and B-326
  can tell T5's file from one changed afterwards.
- **What is served:** the attempt read gains `saved: { paths, saved_at, restored_at, skipped } |
  null`, null when the save failed. The row stays after a restore, so the page can say either. This
  task regenerates `api/openapi.json`.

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
- `a_file_staged_then_edited_keeps_both_contents`: 100 lines staged, then 120 in the folder; after
  the Stop and the next start, the index holds the 100 lines and the folder the 120.
- `a_failed_save_leaves_the_files`: the ref cannot be written; the files are unchanged and the
  scope is freed; the row lists the files with their hashes and no commit.
- `a_save_asks_no_planner_for_a_note`: the save and the restore raise no project change.

**Docs:** the `core-runs` contract (`save_leftovers`, `release_locked`'s step, the attempt read's
`saved`, the table in `owns_tables`); the executors spec (a new rule on an attempt's leftovers); the
code map row for
`saved.rs`; `core-db`'s contract and migration catalog.

### B-322 · The task's next attempt gets its saved work back (F43, F46)

**Change:**
- `Runs::restore_saved(attempt)` runs in `start`, after `begin_attempt` has admitted the attempt
  and before `run_turn` opens its session. A refused Start (a missing input, an overlap, no
  executor chosen) therefore changes no file, and the new attempt already holds the scope.
  - It takes the newest unrestored save **of this same task**: the saved attempt's task is this
    task or one of its recorded ancestors (`Plans::task_lineage_in`), whatever its number was. The
    number alone never matches. A task that replaced another, with no recorded ancestry, gets
    nothing; the save stays listed on the old task's page.
  - It puts the save back with `git restore --source=<sha> --worktree -- <paths>`, plus a delete
    for paths the save deleted. Not `git checkout <sha> -- <paths>`: that also stages them. What
    was staged is staged again from the second parent, when there is one. This is safe beside
    other executors: each commits with `--only` and its exact paths.
  - It is all or nothing: `checks` has already found no clash (below).
  - It does not wait for `checking_lock`: the executor's turn starts right after and overlaps a
    running check exactly as a Start does today.
- **The brief:** `checks` finds a clean folder, so the list of files and the earlier attempt's
  number come from the save, and `first_prompt` takes them as it takes leftovers today.
- **A start that then fails** (its session does not open) goes through `release`, which saves the
  files again under the new attempt. Nothing stays behind in the folder.
- **`last_ended` follows the same ancestry**, so files that were never saved are not handed to
  another task that took the number.
- **A restore is recorded before it touches a file.** The row's `restoring_by` names the new attempt,
  then the files are written, then `restored_at` and `restored_by` are set and `restoring_by` is
  cleared. The ref is deleted last. B-323 settles a restore the daemon did not finish.
- **A clash waits for the person** (Codex's review, 2026-12-21). An executor that starts without the
  earlier work would do it again, so Start is refused before anything is written:
  - A clash is a saved path that is dirty in the folder, differs at HEAD from the save's first
    parent, or is outside the new version's writes (an executor may not commit it there).
  - `checks` finds it. It only reads, so the task page shows it before anyone presses Start:
    `start.allowed` is false with the code `saved_clash`, the paths, and which of the three each is.
  - The person clears the paths and starts again, or chooses **"Start without them"**: the Start
    route takes `without_saved: true`, part of the command's fingerprint. The row records
    `skipped_by`, so no later start asks again; the ref stays, and the brief names the paths and
    how to read the save (`git show <sha>:<path>`).
  - A project agent's `task_start` has no such choice. Its refusal says the person decides on the
    task page.
- **A clash that appears after the check**, or a restore git refuses, ends the attempt as `Failed`
  with that reason, and the save stays whole. An attempt whose restore did not finish saves
  nothing at its release: what is in its scope is not its work.
- **A restore that fails halfway is undone at once**, while Shadows runs. `Runs::undo_restore` is the
  one rule, and B-323 calls the same method after a restart. Under the scope the attempt still
  holds:
  - Each saved path whose folder content and staged content are each the save's or HEAD's goes
    back to HEAD, in both.
  - A path that holds anything else is left as it is and named in the reason and the notice.
  - `restoring_by` is cleared, and only then is the scope freed.
  - If the undo fails too, `restoring_by` stays set and the scope stays held, so no task starts over
    half a restore. The reason says so, and the next Stop of the attempt or a restart tries again.
- **The existing behaviour stays:** a start over leftovers that were never saved (a save that
  failed, or a folder left by an older Shadows) still continues as today.
- **A replayed Start** answers the first attempt and restores nothing.

**Tests (`saved_work.rs`):**
- `the_next_attempt_finds_its_saved_files_in_place`: the files are back, and the brief names
  attempt 1 and the files, as `leftovers.rs` checks today.
- `a_clash_refuses_the_start_and_names_the_paths`: one case each for a dirty path, a path committed
  since the save, and a path outside the new writes. No attempt is recorded, no file is changed, and
  `Runs::task` answers the same refusal.
- `starting_without_the_saved_files_is_recorded`: the attempt runs on the folder as it is, the brief
  names the save, the ref is still there, and the next start does not ask again.
- `a_planners_start_cannot_skip_a_clash`.
- `a_clash_after_the_check_fails_the_attempt_and_saves_nothing`.
- `a_restore_that_fails_halfway_is_undone`: ten saved files, git fails on the sixth. The folder
  and the index are clean, the save still holds ten, the attempt is `Failed` with the reason, and the next
  start puts all ten back.
- `an_undo_that_fails_keeps_the_scope`: another task over those paths is refused until it succeeds.
- `a_carried_task_in_a_new_version_gets_the_save`: through the lineage, its number changed too.
- `another_task_with_the_same_number_gets_nothing`: v2 replaces T5 with a new T5; its folder stays
  clean, its brief names no earlier attempt, and the save stays unrestored.
- `reading_a_task_puts_nothing_back`: `Runs::task` answers `start.allowed`, and the folder and the
  row are unchanged.
- `a_refused_start_puts_nothing_back`: a missing input refuses the Start; the folder stays clean and
  the save stays unrestored.
- `a_start_whose_session_fails_saves_the_files_again`.
- `leftovers.rs`: a case whose files are now saved at the end asserts the save; the case of files
  that were never saved stays green.

**Docs:** contract (`restore_saved`, `start`, `checks`, the `saved_clash` refusal), executors spec,
and
`api/openapi.json` for `without_saved`.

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
  `refs/shadows/saved/<attempt id>` for the attempt and records it instead of saving again. Its
  paths are those where the saved commit **or its second parent** differs from the first parent: a
  file staged and then returned to its first content differs only in the second. Recovery then
  finishes putting them back to HEAD, only where the file still equals the save.
- **A daemon that died during a restore** leaves `restoring_by` set and an attempt whose session
  never opened, so nothing in the folder is that attempt's work. Recovery must not save it: half a
  restore would become the newest save and hide the whole one.
  - Recovery calls `undo_restore` (B-322): the files go back to HEAD, one that may be the person's
    edit is left and named, and the scope is freed.
  - The save stays whole and unrestored. The next start restores it from the beginning.
  - When every file was written and only the row was not, the same steps apply: nothing was lost.

**Tests:**
- `recovery_undoes_half_a_restore`: two of three files written, then the daemon stops; the folder is
  clean, there is still one save with three files, and the next start puts all three back.
- `recovery_leaves_a_file_the_person_changed_during_a_restore`.
- `recovery_saves_an_interrupted_attempts_files`.
- `recovery_finishes_a_save_the_last_daemon_did_not`: an attempt already `Stopped`, unreleased.
- `recovery_records_a_ref_with_no_row`, and `recovery_finds_a_file_that_is_only_staged`: staged, then
  returned to HEAD's content in the folder; the row lists it, and the next start stages it again.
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
  they are back in place (B-322 relies on it). Only the line of a start without them is new.
- **Prompts:** `core-harness`'s executor prompt has no change. The brief carries it.

**Tests:** notify and brief tests in `crates/shadows-core/tests/runs_attempts/` assert the
lines.

**Docs:** contract and executors spec.

### B-325 · An attempt's files, by path (Mohammed, 2026-12-21)

**Change:** one read, `Runs::changes(attempt) -> AttemptChanges`, in
`crates/core-runs/src/changes.rs`, served at `GET /api/attempts/{id}/changes`:
- `writes`: the patterns the attempt may write, as stored.
- `declared`: the files its contract names, each with its action (create, modify, delete). Empty for
  a task without a contract.
- `files`: each path it changed, `modified`, `added` or `deleted`, and whether it was declared.
- `source`: where `files` was read.
  - `folder`: its scope is still held and it has no commit. The dirty paths its writes admit.
  - `commit`: its commit's files.
  - `saved`: its saved work (B-321).
  - `left`: its save failed, so its files stayed in the folder. Each says whether its content is
    still what the attempt left, or has changed since.
  - `none`: it ended having changed nothing, so `files` is empty.
- At most 500 files, with `more` counting the rest.

It writes nothing and stores nothing. The source is also how sure the answer is, and the page says so:

| Source | What Shadows can say |
|---|---|
| `commit` | The executor committed it |
| `folder`, `saved`, `left` with the same hashes | Seen inside this attempt's writes while it ran or when it ended |
| `left` with another hash, in the folder or staged | Changed since, by an unknown source |

This is not `GET /api/attempts/{id}/files`, which answers one file's text.

**Tests (`runs_attempts/changes.rs`):**
- `a_running_attempt_lists_what_it_changed_so_far`: one modified, one added and one deleted file, and
  a declared file not yet written; the person's file outside the writes is absent.
- `a_committed_attempt_lists_its_commit`, `a_stopped_attempt_lists_its_save`,
  `an_attempt_that_changed_nothing_lists_nothing`.
- `a_failed_save_lists_what_was_left`: the files are listed; one the person then edits reads as
  changed since, and so does one that is only staged again with other content.
- The route's test in `crates/shadows/tests/`, and `cargo test -p shadows --test openapi`.

**Docs:** contract (`changes`), executors spec, the code map row for `changes.rs`.

### B-326 · A check names the task whose files stopped it (F44)

A failed save, or files left by an older Shadows, can still stop a check.

**Change:** `attempt_writes` answers each scope with its attempt. For each leftover path outside the
checked task's writes, `run_check` names the owner only when it is known:
- **An attempt holds a scope admitting it now:** "T5 (Staff and permissions, attempt 1, running) has 2
  uncommitted files: <paths>. T6's check did not run."
- **An attempt's failed save recorded it, and both its hashes are unchanged:** "T5 (Staff and
  permissions, attempt 1, stopped) left 2 uncommitted files: <paths>. T6's check did not run."
- **Anything else:** "<paths> changed, and no attempt is working on them: the source is unknown. T6's
  check did not run." That an ended attempt once could write the path is not evidence: after T5
  stops, the person may edit the same file.

The outcome, `foreign_leftovers` and what a recheck does with them do not change.

**Tests:** beside the existing leftover checks: `a_check_names_the_task_that_left_files` and
`a_file_edited_after_a_stop_is_not_the_stopped_tasks`: T5's save succeeded, then the person edits one
  of its files; the check says the source is unknown.

**Docs:** contract (`run_check`, `attempt_writes`) and executors spec.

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
  - Not yet put back: "Saved: <N> files", which opens the attempt's files (F-201), with "Put back when
    you start T<n> again."
  - Put back: "<N> files put back", without the promise.
  - Skipped: "<N> files kept aside", with how to read them.
  - `null`: nothing.
- When Start is refused with `saved_clash`, the task page lists the paths, each with its reason
  (changed in the folder, committed since, or outside this version's files), and offers "Start
  without them" behind a `ConfirmPanel`: "The executor starts from the files as they are now. The
  saved files are kept aside."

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
- A clash lists its paths and reasons; "Start without them" sends one Start with `without_saved`
  after the confirmation, and closing the dialog sends nothing.
- An attempt with saved files lists them; one whose files were put back says so; one with none
  shows nothing.

### F-201 · The task page shows the attempt's files (Mohammed, 2026-12-21)

**Change:** the task page's Run tab gains a "Files" section from B-325's read:
- one row per path: Modified, New or Deleted, in words and not by colour alone;
- declared files not yet touched, as "Not started" while the attempt runs and "Not changed" after;
- a changed file the contract did not name, marked "Not in the task's contract";
- the source in one line: "In the project folder now", "In commit <sha>", "Saved", or "Left in the
  folder: saving failed", with "Changed since, source unknown" on each file that did.

It is read when the tab is open, again when the attempt's progress event arrives, and every 10
seconds while the attempt runs and the tab is visible: a file write raises no durable event. F-200's
"Saved: <N> files" opens this section instead of drawing its own list.

**Touch:** `web/src/app/tasks/` (a new `attempt-files.tsx`, its test, the page and the contract),
`web/src/api/`, `web/src/stream/refresh.ts` if the attempt's reads do not already cover it.
**Needs:** B-325, F-200.

**Tests:** each state's row; a running attempt with nothing changed yet; the polling stops when the
attempt ends or the tab is left.

---

## Not in this plan

- A worktree per attempt (option (a)), for truly parallel executors. Mohammed chose (b), and
  D3 of the executors spec keeps one folder. It would need a merge step, and dependencies, ports
  and a database per folder. What would reopen it: checks that wait too long because some executor
  is always running (`wait_for_quiet` runs a check only when no executor's turn does).
- Letting T6's check run over T5's files because Shadows knows they are T5's. Knowing the owner does
  not isolate the files: a broken file of T5's fails T6's `go test ./...`. So they are set aside.
- Resuming a cut task by itself when the limit resets (F46's second half). That wakes the
  Planner. L1 takes it as a "Continue" button the person presses, never by itself.
- Restoring or discarding a save without starting its task. The page lists the files, and the ref
  keeps them until the task starts again.
- Saving a person's own dirty files outside the attempt's writes. They are never touched.
