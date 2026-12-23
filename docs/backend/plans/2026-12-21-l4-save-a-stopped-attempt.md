# L4 · A stopped or cut attempt's work is saved and put back: Plan

Status: **implemented on the local branch**, approved by Mohammed on 2026-12-21, with one condition that B-321 now holds: a change made
after the copy was taken is never overwritten, and a cleaning that fails halfway is handled. Its
tasks are B-321 to B-326 in `docs/backend/stages.md`, and F-200 and F-201 in
`docs/frontend/stages.md`. Codex reviewed it three times, in place of the leads. No further review of
the plan.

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
- **Taking the copy:** `Git::copy_paths(&self, name: &str, paths: &[String], message: &str)`, in
  `git.rs`, writes the copy and changes no file of the project:
  - With a temporary index (`GIT_INDEX_FILE` in a temp file) it reads HEAD's tree, stages exactly
    `paths` (`git update-index --add --remove -- <paths>`, at most 100 paths a call, for Windows'
    command length), and writes the tree. Not `git add -A`: it refuses a file that is staged and
    ignored, and takes in a whole folder that replaced a deleted file.
  - **The staged copy is kept too.** An executor can `git add` a file and then edit it again. When
    any of `paths` is staged with content that differs from HEAD's, those index entries
    (`git ls-files -s`) first become their own tree and commit: the saved commit's second parent, as
    `git stash` does. The first parent is always HEAD.
  - `git commit-tree`, then `git update-ref refs/shadows/saved/<attempt id> <sha>`. The commit's
    author and committer are Shadows', given in the environment, so a machine with no Git identity
    still saves.
  - `Git::run` keeps its behaviour; a private form of it takes the extra environment.
- **`Runs::save_leftovers(attempt)`** (new, `crates/core-runs/src/saved.rs`), only for an attempt with
  no commit whose session is closed, in this order:
  1. Read the dirty paths (`Git::changed`) its writes admit. None: nothing to save.
  2. Hash each, in the folder (`Git::hash`, raw bytes) and staged (`git ls-files -s`).
  3. Write the row: every path with its two hashes, each `left`, and no `commit_sha` yet. A daemon
     that stops at any later step leaves a row that says which files to look at.
  4. Take the copy, then set `commit_sha`. From here on nothing can be lost.
  5. **Clean, path by path.** Immediately before each path, hash it again both ways:
     - Both equal step 2's: the path goes back to HEAD, folder and index (`git restore
       --source=HEAD --staged --worktree -- <path>`; a new file is unstaged and removed).
     - Either differs: somebody changed it after the copy. **It is left exactly as it is**, and its
       entry says `kept`.
     - Git fails on it: it is left, its entry says `failed`, and the next path goes on.
  6. Write each entry's result and `cleaned_at`.
- **The row**, `run_attempt_saved`, one per attempt, migration `0104_attempt_saved.sql`, owned by
  Runs: `attempt_id` (PK), `commit_sha` (null when the copy failed), `files_json`, `saved_at`, `cleaned_at`,
  `restoring_by`, `restored_at`, `restored_by`, `skipped_by`. An entry of `files_json` holds the
  path, what happened to it (modified, added, deleted), both hashes, and `state`: `cleaned`, `kept`,
  `failed`, or `left` when no copy was taken. A file is unchanged since only when **both** hashes
  are the same.
- **What a hash check cannot close:** an edit in the instant between the last hash and git's write of
  that one path. The copy never holds it. Accepted, and written in the contract.
- **When it runs:** when an attempt's session has been closed for good and before its scope is freed.
  - Every place that frees a scope goes through it: `release_locked` (`watch.rs`), and
    `close_if_idle` (`message.rs`), which frees a stopped attempt's scope after a question. Today
    its first check, `dispatch_barrier`, is true for an ended attempt that still holds its scope,
    so it returns before freeing it. This task fixes that.
  - **A contract conflict's stop is one of these endings.** Its files are set aside like any other's,
    and the next Start finds them. The contract's rule "a conflict stop keeps the executor's
    uncommitted files" becomes "keeps them aside"; nothing is lost or committed, as before.
  - An attempt with a commit, or with no dirty path of its own, frees its scope at once, as today.
  - Otherwise it needs `checking_lock`. Free: it saves there and then. Held by a running check: a
    background pass waits for it. **Stop never waits:** the session is closed, Stop answers, and
    until the save ends the scope stays held and a Start of the task answers `TaskBusy`. For that,
    `checks` asks whether the scope is held before it looks for dirty files: `last_ended` skips an
    unreleased attempt, so the dirty files would answer `DirtyScope` first.
  - What follows a release (the notice, a pending conflict notice, `pump`) follows the save, in the
    same pass, so a notice says what really happened. This holds for Stop, `abandon` and the watch.
  - Lock order: `checking_lock`, then the thread's message lock; never the other way. After
    waiting, the pass looks again at `message_in_flight`: a question asked meanwhile may have
    opened the session, and then `close_if_idle` releases later, as today.
- **Once per attempt:** under the lock, the pass reads the attempt again and does nothing when its
  scope is already free. A second `release` must never save a later attempt's files.
- **No copy could be taken:** it is logged, no file is changed (today's behaviour), the scope is
  freed, and the row lists the files as `left` with no `commit_sha`. B-325 lists them, and B-326 can tell
  T5's file from one changed afterwards.
- **What is served:** the attempt read gains `saved: { files: [{ path, state }], saved_at,
  restored_at, skipped } | null`, null only when the attempt has no row. The row stays after a
  restore, so the page can say either. This task regenerates `api/openapi.json`. The end of a
  background save journals `TaskProgressChanged` (`attempt_progress_in`), so an open page reads it.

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
- `a_file_staged_then_edited_is_copied_twice`: 100 lines staged, then 120 in the folder; the saved
  commit holds the 120 and its second parent the 100.
- `a_failed_copy_leaves_the_files`: the ref cannot be written; the files are unchanged and the scope
  is freed; the row lists them as `left`, with both hashes and no commit.
- `an_edit_after_the_copy_is_never_overwritten`: a gate for tests holds the pass between the copy and
  the cleaning; the person edits one file in the folder and only stages another. Both stay exactly
  as edited, their entries say `kept`, the rest are cleaned, and the copy still holds the attempt's
  own contents.
- `a_cleaning_that_fails_halfway_keeps_the_copy`: git fails on the second of three paths. The first
  and the third are cleaned, the second stays and says `failed`, the copy holds all three, the scope
  is free.
- `a_machine_with_no_git_identity_still_saves`.
- `a_question_to_a_stopped_attempt_saves_when_it_closes`: through `close_if_idle`.
- `a_save_asks_no_planner_for_a_note`: the save raises no project change.

**Docs:** the `core-runs` contract (`save_leftovers`, `release_locked`'s step, the attempt read's
`saved`, the table in `owns_tables`); the executors spec (a new rule on an attempt's leftovers); the
code map rows for both `saved.rs`; `core-db`'s contract and migration catalog.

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
  - A saved path the cleaning left behind (`failed`) and whose two hashes are unchanged is already in
    place: it is no clash, and the restore skips it.
  - Any other saved path is a clash when it is dirty in the folder (a `kept` one too), differs at
    HEAD from the save's first
    parent, or is outside the new version's writes (an executor may not commit it there).
  - `checks` finds it. It only reads, so the task page shows it before anyone presses Start:
    `start.allowed` is false with the code `saved_clash`, the paths, and which of the three each is.
  - The person clears the paths and starts again, or chooses **"Start without them"**: the Start
    route takes `without_saved: true`, part of the command's fingerprint. `Runs::start` keeps its
    signature: the choice is a second method, and both call one private body. The row records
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
- `a_file_staged_then_edited_keeps_both_contents`: 100 lines staged, then 120 in the folder; after
  the Stop and the next start, the index holds the 100 lines and the folder the 120.
- `a_clash_refuses_the_start_and_names_the_paths`: one case each for a dirty path, a path committed
  since the save, and a path outside the new writes. No attempt is recorded, no file is changed, and
  `Runs::task` answers the same refusal.
- `starting_without_the_saved_files_is_recorded`: the attempt runs on the folder as it is, the brief
  names the save, the ref is still there, and the next start does not ask again.
- `a_planners_start_cannot_skip_a_clash`.
- `a_clash_after_the_check_fails_the_attempt_and_saves_nothing`.
- `a_restore_that_fails_halfway_is_undone`: ten saved files, git fails on the sixth. The folder
  and the index are clean, the save still holds ten, the attempt is `Failed` with the reason, and
  the next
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

- `a_file_the_cleaning_could_not_move_is_no_clash`.
- `a_restore_asks_no_planner_for_a_note`.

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
- An unreleased attempt with no commit may already have a row, when the daemon stopped inside its
  save (B-321's steps):
  - No `commit_sha` and no ref: the save starts again from step 1 and replaces the row.
  - No `commit_sha`, but `refs/shadows/saved/<attempt id>` exists: the copy was taken. Recovery sets
    `commit_sha` from the ref, then cleans.
  - `commit_sha`, but no `cleaned_at`: recovery runs step 5 for the paths still `left`. One already at
    HEAD in the folder and the index is `cleaned`; one with both recorded hashes is cleaned; any
    other is `kept`.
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
- `recovery_finishes_a_cleaning`: the daemon stopped after the first of three paths, and the person
  edited the third before the restart; the second is cleaned and the third is kept.
- `recovery_takes_up_a_copy_the_row_does_not_name`: the ref exists and `commit_sha` is empty. One of
  its
  files is only staged (staged, then returned to HEAD's content in the folder); the next start stages
  it again.
- `a_start_during_recovery_waits_for_the_save`: it answers `TaskBusy`, then starts and gets the
  files back.
- `a_missing_folder_frees_the_scope`.

**Docs:** contract (`recover`, `settle_running`) and executors spec.

### B-324 · The executor and the Planner are told

**Change:**
- **The Planner's notice** for a stopped, failed or interrupted attempt (`notify.rs`) adds one
  line: "Its uncommitted files (N) were set aside and will be put back when T<n> starts again."
  The notice is resolved after the save ended, so the line says what happened: with nothing saved
  it is left out, and the files still in the folder (`kept`, `failed`, `left`) are named, as today
  (`left_files`). The card gains `saved_files` beside it. A notice still owed when the daemon stops
  is sent by recovery, as today.
- **An external author** waiting in `task_wait` reads the same line.
- **The restarted executor's brief** already names the earlier attempt and its files when
  they are back in place (B-322 relies on it). Only the line of a start without them is new.
- **Prompts:** `core-harness`'s executor prompt has no change. The brief carries it.

**Tests:** in `runs_attempts/stops.rs`: `a_stop_notice_names_what_was_set_aside`,
`a_restart_notice_names_what_was_set_aside` and `a_notice_names_a_file_kept_in_the_folder`; the
brief's line in `saved_work.rs`. And one live test in `runs_attempts/live.rs` on the signed-in
Claude Code
subscription: `live_a_stopped_executors_files_come_back`. A real executor writes a file and is stopped
before its commit, the folder is clean, the next attempt finds the file and commits it.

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
  - `saved`: its saved work (B-321). An entry `kept` or `failed` says it is still in the folder.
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

**Change:** `attempt_writes` keeps the compact scope list. Only a blocked check needs the
attempts and recorded hashes from `check_scopes`. For each leftover path outside the
checked task's writes, `run_check` names the owner only when it is known:
- **An attempt holds a scope admitting it now:** "T5 (Staff and permissions, attempt 1, running) has 2
  uncommitted files: <paths>. T6's check did not run."
- **An attempt's row says it stayed in the folder (`left` or `failed`), and both its hashes are
  unchanged:** "T5 (Staff and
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
- The selected running attempt in `conversation/dock-executors.tsx` gets the same Stop dialog.
  `background-tasks.tsx` stops a session task, which has no executor attempt or saved files. The Planner's own Stop (`use-stop.ts`) is not an
  attempt and stays one click.
- The task page always shows an ended attempt's saved work, from `Attempt.saved`:
  - Not yet put back: "Saved: <N> files", which opens the attempt's files (F-201), with "Put back when
    you start T<n> again."
  - Put back: "<N> files put back", without the promise.
  - Skipped: "<N> files kept aside", with how to read them.
  - `null`: nothing.
- The notice card in the conversation (`conversation/notice-item.tsx`) shows `saved_files` beside the
  files left in the folder.
- When Start is refused with `saved_clash`, the task page lists the paths, each with its reason
  (changed in the folder, committed since, or outside this version's files), and offers "Start
  without them" behind a `ConfirmPanel`: "The executor starts from the files as they are now. The
  saved files are kept aside."

**Touch:** `web/src/app/tasks/task-header.tsx`, `task-page.tsx`, their tests,
the dock, shared Stop confirmation, conversation notice, API calls, stream decoder, generated
deadlines, affected tests and contracts. The Start command includes the explicit skip choice.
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
