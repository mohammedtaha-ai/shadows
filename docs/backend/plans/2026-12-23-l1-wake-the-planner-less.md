# L1 · Wake the Planner less, and continue after a usage limit: Plan

> **For the builders:** tasks go through this repo's own roles (`docs/backend/AGENTS.md`,
> `docs/frontend/AGENTS.md`), dependent tasks to one builder in one message. Steps use checkboxes.

Status: **draft, 2026-12-23**, changed the same day after Mohammed read it: the compaction size is his to
choose in the Context panel (never a fixed 200k), and limits are kept for each account. It waits for
Codex's review, then Mohammed's approval. Its tasks are in no stages file until then.

**Goal:** the Planner's conversation costs fewer cache-read tokens (L1's target is 40%), the person chooses
when it compacts, and work cut by a usage limit shows that it waits and goes on with one press.

**Architecture:** no new service. `shadows-agent` names a limit by the CLI's own code; `Turns` stores
it on the turn, holds and joins waiting notices, and has one new method, `wake`; `Runs` copies the cut
to the attempt and adds the Planner's spend to `plan_usage`; `Design` and `Plans` say what the person
answered; `Harness` knows which account a CLI is signed in to, and compacts a Claude Planner at the size
the person chose.

**Tech stack:** Rust, SQLx with SQLite, axum, React with TanStack Query. No new dependency.

**Spec:** L1 in [the live-run fixes plan](2026-12-21-live-run-fixes.md) §3, decided by Mohammed on
2026-12-21. **Findings:** 2, 9, 15, 29, 32 and 46 of
[the Nabd live run](../../evidence/2026-12-21-nabd-live-run.md).

## What was measured (2026-12-23)

Read only, on this machine's development database and Claude transcripts: 15 Planner conversations,
427 model calls, 68.7M cache-read tokens.

| Question | Answer |
|---|---|
| How large does the context get? | Up to 498k tokens. The CLI runs the Planner on a 1M window, so it compacts very late |
| What do queued notices cost when each takes its own turn? | 94 notice turns; joining those already waiting gives 92 |
| What would a pause before waking an idle Planner join? | Of 70 idle arrivals, waiting 20 s leaves 69 wakes; 60 s leaves 59 |
| What does a smaller compaction window save? | Simulated: 500k saves 6%, 400k 14 to 15%, 300k 29 to 31%, with 1, 1 and 4 compactions in all. (200k saves 43 to 48%; Mohammed refused it) |

So **the four items decided on 2026-12-21 do not reach 40% by themselves**: the cost is the size of
the context at each model call, more than the number of wakes. `vision_propose` was not measurable
here; the Nabd run made 31 such calls. The simulation compacts to 45k or 70k and does not count the
summary's own cost.

**So the 40% is not expected at the default.** Auto (400K) saves about 15% on these conversations and
300K about 30%, before the other items. The person chooses; the rerun of the Nabd brief says what each
costs.

## What the code does today

- **A limit is not recognised.** Claude's adapter answers the prompt with an error whose
  `data.errorKind` is `rate_limit`. `AcpError::from_rpc` keeps only the text. Codex answers
  `turn/completed` as `failed` with `turn.error.codexErrorInfo` = `usageLimitExceeded`;
  `codex/prompt.rs` keeps only the message. Both are stored as `Failed`, stage `Run`.
- **The reset time is not always reported.** The adapter forwards Claude's `rate_limit_event` only
  after the turn has had one model answer, so a turn refused at its first call brings none. When it
  comes, it holds `status`, `resetsAt` and `rateLimitType`; a recorded real cut had
  `"rejected"`, `1795479600`, `"five_hour"`. `harness_limit` keeps the last windows either way.
- **The first turn's session is lost.** `watch_turn` records a new session's id only when the
  prompt answered without an error. A conversation cut in its first turn opens a new, empty session
  after a restart.
- **A limit spreads.** An executor cut by it notifies the Planner; an idle Planner is woken and is
  cut too (finding 7).
- **Queued notices** wait in `queued_message` and are sent one per turn (`Turns::send_next`), only
  after a `Completed` turn. A daemon start sends none.
- **Every turn already carries context blocks** (`Prompt::compose`): changes, planning context, focus,
  plan, stage. None says what the person approved.
- **`task_executor_set` already takes a list** of tasks; nothing to do there.
- **Limits are one row for each CLI** (`harness_limit`, keyed by `harness_kind`), so a second account signed in
  to the same CLI overwrites the first one's figures. Both CLIs say who is signed in: `claude auth status
  --json` (`email`, `orgId`; about 0.5 s, no model call) and Codex's `account/read` (`userId`, `workspaceName`).
- **The compaction size is the CLI's setting `autoCompactWindow`**, 100000 to 1000000. Probes on 2026-12-23 with
  Claude Code 2.1.357 and `/context`: 300000 reads `/ 300k`, 500000 reads `/ 500k`, each with a 33k buffer.
  Without it Opus and Haiku read `/ 1m` and Sonnet `/ 400k`. The CLI's own `"auto"` means 1m for Opus, so it
  is not the "Auto (400K)" the Claude app shows. The adapter has no way to change it in a running session.

## Decisions this plan makes

1. **A limit is told by code only**, never by text: `errorKind == "rate_limit"`, or
   `usageLimitExceeded`. A short provider throttle carries the same Claude code; it is shown the same
   way with an unknown reset time, so Continue is enabled at once.
2. **`Failed` stays the stored state**, with a new nullable `limit` beside it. No enum value is added,
   so `API` stays 2, and an old reader still sees a failure.
3. **Continue is disabled only on a time the provider gave for this cut** (`reported: true`), and only while the
   same account is signed in. A time
   taken from the stored windows is shown as "probably" and never disables the button. The server
   refuses nothing: pressing too early costs one refused call.
4. **Limits are kept for each account of a CLI** (B-337). Signing in to another account frees the work at once:
   Continue is enabled, and the first account's figures are still there when it comes back. Shadows keeps
   a hash as the account's key, never its email.
5. **No waiting window for an idle Planner** (item 2 said "or within a short window"). It would join
   one wake in 70 and needs a timer that survives a restart. Only notices already waiting are joined.
6. **Answers are read, not queued** (item 1 said "queues a short fact"). Each turn reads what the
   person answered since the last turn that heard it. Nothing new is stored to deliver, and a
   restart loses nothing.
7. **New: the person chooses when a Claude Planner compacts** (B-334, F-210), as in the Claude app: Auto (400K),
   1M, 500K, 400K or 300K, in the conversation's Context panel or by typing `/autocompact`. Either way the
   conversation shows the command and its confirmation. Auto is the default and marked Recommended.
   The choice is kept for each model, as the effort is, and holds for every Planner conversation on it.
   A smaller size summarises more often, so a detail said early may be lost sooner; plans, the vision,
   decisions and reports stay readable through Shadows' tools, and the planning context is sent again.

## Global constraints

- Start at `crates/shadows-core/src/app.rs`. No new service and no second way in. A task that finds
  no owner stops and reports.
- A new operation is one method on one service, with its `contract.yaml` line in the same commit.
  HTTP and MCP call the same method. A new file gets its row in `docs/codebase/README.md` or the web
  code map.
- Served changes regenerate `api/openapi.json` (`UPDATE_OPENAPI=1 cargo test -p shadows --test openapi`)
  and `web/src/api/schema.d.ts` (`npm run gen:api`), and are additions only: `API` stays 2.
- Shadows never resumes work by itself after a limit.
- Existing rows are test data: a migration adds nullable columns and fills nothing in.
- No new `fake-acp` or `fake-codex` scenario. Tests use recorded JSON, seeded rows, or the CLI itself.
- Checks per task: `cargo test -p <crate>` and clippy for each crate touched. Web: the task's tests,
  `npm run typecheck`, `npm run lint`, `npx vitest run src/codemap.test.ts src/architecture`.

## Review focus

1. A conversation cut in its **first** turn, then a daemon restart: Continue goes on in the same
   session, not an empty one (B-330).
2. **Several executors cut together**, the Planner idle: no Planner turn starts, and all their notices
   are still there for the next one (B-331).
3. A person's **Send now** takes a notice while a joined turn is starting: no notice is sent twice, and
   none is left behind (B-333).
4. An approval given **while the Planner's turn runs**, or before a turn that then fails: the next turn
   that completes hears it (B-332).
5. One bad item in a **list of vision cards**: no card is written, and the refusal names the item (B-335).
6. The person **signs in to another account while a session is open**, or after a cut: the next turn runs on, and
   is counted for, the new account (B-337).
7. The size is changed **while a turn runs**: the turn is not touched, and the next one uses it (B-334).

---

## Backend

### B-337 · Limits belong to an account

**Owner:** `Harness`; `shadows-agent` reads the CLI's answer. **Built first:** B-330 needs it.

**Files:**
- Create: `crates/core-db/migrations/0105_account_limits.sql`, `crates/shadows-agent/src/account.rs`,
  `crates/core-harness/src/account.rs`
- Modify: `crates/shadows-agent/src/{claude.rs,codex/session.rs}`,
  `crates/core-harness/src/{access.rs,lib.rs,sessions.rs,store/limits.rs}`, `crates/core-turns/src/turn.rs`,
  `crates/shadows-http/src/{harness.rs,deadline.rs}`
- Test: `crates/shadows-agent/src/account.rs` (its test module), `crates/shadows-core/tests/sessions.rs`,
  `crates/shadows/tests/harness_observation.rs`

**Produces:**

```rust
// shadows-agent: an opaque key, served as text
pub struct AccountKey(String);
impl AccountKey {
    pub fn from_claude_status(stdout: &str) -> Option<AccountKey>;
    pub fn from_codex_account(answer: &Value) -> Option<AccountKey>;
}
// Harness
pub async fn current_account(&self, kind: &str) -> Option<AccountKey>; // asks the CLI now, at most 5 s
pub async fn record_limits(&self, kind: &str, account: Option<&AccountKey>, limits: &AccountLimits) -> …;
pub async fn latest_limits(&self, kind: &str, account: Option<&AccountKey>) -> …;
OpenSession { /* … */ pub account: Option<AccountKey> }
// GET /api/harnesses/{kind}/account -> 200 { account: string | null }  (current_account)
```

- **The key** is the SHA-256, in hex, of the CLI's kind and: for Claude `email` and `orgId`, or `authMethod` and
  `apiProvider` when it is no claude.ai login; for Codex `userId` and `workspaceName`, or the account's `email`
  without a `userId`. Signed out, unreadable or late is `None`. An AYLUL thread's key is its provider's slug.
  The email is never stored, logged or served.
- **The Claude check** runs the configured executable with `auth status --json` through `shadows-process`, with
  the environment the adapter gets. Codex is asked on the thread's connection, or on a short probe one as
  the model catalog does.
- **The table** `harness_limit` is made again with the key `(harness_kind, account)`; its old rows are dropped.
  An unknown account has its own row, `''`. A new table `harness_account(harness_kind PRIMARY KEY, account,
  seen_at)` keeps the last one seen, whose limits `Harness::list` and `limits_of` answer.
- **When a turn starts**, the account is read beside opening the session. If the session was opened under another
  known account it is closed and resumed, so the CLI reads the new login. An executor's is read when it opens.

- [ ] **Step 1: failing tests**
  - `two_accounts_have_two_keys`: same email with two `orgId`s, and two emails, all differ; the same twice is equal.
  - `a_key_never_holds_the_email`; `signed_out_and_unreadable_are_no_account`.
  - `sessions.rs::a_second_account_keeps_its_own_limits`: A, then B, then A again → each reads its own figures.
  - `sessions.rs::a_changed_account_reopens_the_session`: the same native session id on a new process; the same
    or an unknown account keeps the process.
  - `harness_observation.rs::the_account_route_answers_a_key_or_null`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p shadows-agent -p core-harness -p core-turns` and the two test files above.
- [ ] **Step 5: live check.** Read the route on the signed-in CLIs. Mohammed signs in to a second account in
  a terminal, sends a message, and the Context panel shows that account's limits; then back.
- [ ] **Step 6:** amend the harness-controls spec §12.8, contracts, `api/`; commit
  `feat(harness): keep usage limits for each account`.

### B-330 · A turn cut by a usage limit says so

**Owners:** `shadows-agent`, `Operations` (the row), `Turns` (the ending), `Harness` (the windows). **Needs:** B-337.

**Files:**
- Create: `crates/core-db/migrations/0106_limit_cut.sql`
- Modify: `crates/shadows-agent/src/{acp.rs,connection.rs}`, `acp/connection.rs` (`from_rpc`),
  `codex/prompt.rs` (`dispatch`), `events/limits.rs`; `crates/core-operations/src/store/lifecycle.rs`
  (`failed_in`) and its reads; `crates/core-turns/src/{model.rs,turn.rs}`, `store/operation.rs`;
  `crates/core-harness/src/{access.rs,store/limits.rs}`
- Test: `crates/shadows-agent/src/acp_tests.rs`, the test modules of `codex/prompt.rs` and
  `events/limits.rs`, `crates/shadows-core/tests/operation_lifecycle.rs`

**Produces:**

```rust
// shadows-agent: events/limits.rs, served
pub struct LimitCut {
    pub resets_at: Option<i64>, // Unix seconds
    pub reported: bool,         // the provider gave this time for this cut
    pub account: Option<AccountKey>, // the account that was cut
}
impl AccountLimits {
    /// `resetsAt` of a report whose `status` is "rejected".
    pub fn rejected_until(rate_limit: &Value) -> Option<i64>;
}
// both error types get the variant; the text is the provider's message
AcpError::UsageLimit(String)
ConnectionError::UsageLimit(String)
// Harness
pub async fn limit_cut(&self, kind: &str, account: Option<&AccountKey>,
    rejected_until: Option<i64>, now: i64) -> Result<LimitCut, StorageError>;
// core-turns
pub struct Operation { /* … */ #[schema(required)] pub limit: Option<LimitCut> }
```

`limit_cut`'s rule, in order: `rejected_until` later than `now` → that time, `reported: true`. Else,
of **that account's** stored windows that reset after `now` with `utilization >= 0.9`, the one with the highest
utilization → its time, `reported` only when its utilization is at least 1.0. Else no time and
`reported: false`. An unknown account uses no stored window.

The migration adds `limit_json TEXT` to `operation` and to `run_attempts` (used by B-331).

- [ ] **Step 1: failing tests**
  - `acp_tests.rs::a_rate_limit_error_is_a_usage_limit`: code `-32603`, message
    `Internal error: You've hit your 5-hour limit · resets 3:20am (Asia/Aden)`, data
    `{"errorKind":"rate_limit"}` → `AcpError::UsageLimit` with that message. The same message
    without `data` → `AcpError::Rpc`. `errorKind` `overloaded` and `billing_error` → `AcpError::Rpc`.
  - `codex/prompt.rs::a_usage_limit_failure_is_a_usage_limit`: `turn/completed`, `failed`,
    `codexErrorInfo` `usageLimitExceeded` → `Err(ConnectionError::UsageLimit(_))`; with
    `rateLimitExceeded`, or none → `Ok(TurnEnd::Refused(_))`, as today.
  - `events/limits.rs::only_a_rejected_report_gives_a_reset`: `{"status":"rejected","resetsAt":1795479600}`
    → `Some(1795479600)`; `"allowed_warning"` → `None`.
  - `operation_lifecycle.rs::a_limit_cut_is_kept_with_its_turn`: a failed turn with a cut reads back
    `status_kind == "Failed"` and the same `limit`, after the storage is opened again.
  - `operation_lifecycle.rs::the_reset_time_follows_the_rule`: reported and in the future; five-hour
    0.97 with seven-day 0.92 → the five-hour time, `reported: false`; five-hour 1.0 → `reported: true`;
    five-hour 0.5 → `None`; a window already past → `None`; another account's full window → `None`.
- [ ] **Step 2:** run them; they fail on the missing variant, method and column.
- [ ] **Step 3: implement.** `accept` keeps the turn's latest `rejected_until`. `watch_turn` handles
  `UsageLimit` with its own arm: `limit_cut`, then the failed ending with the cut. The adapter
  is closed, so the next turn resumes with whoever is signed in then. A new session's id is recorded on `UsageLimit` as on success; move that rule
  to a private function `keeps_session(&answer)` with a unit test for `Ended`, `UsageLimit` (both
  true) and `Closed` (false).
- [ ] **Step 4:** the tests pass; `cargo test -p shadows-agent -p core-turns -p core-harness -p core-operations`.
- [ ] **Step 5:** amend `docs/core/specs/2026-09-24-harness-controls-design.md` (limits) and the four
  contracts; commit `feat(turns): tell a usage limit from a failure`.

### B-331 · A task cut by the limit waits, and does not wake the Planner

**Owner:** `Runs`. **Needs:** B-330.

**Files:** `crates/core-runs/src/{model.rs,watch.rs,notify.rs,store/conflict.rs,store/mod.rs}`;
`crates/core-turns/src/{queue.rs,store/queue.rs}`. Test: `crates/shadows-core/tests/runs_attempts/stops.rs`,
`crates/shadows/tests/message_queue.rs`.

**Produces:**

```rust
pub struct Attempt          { /* … */ #[schema(required)] pub limit: Option<LimitCut> }
pub struct TaskProgress     { /* … */ #[schema(required)] pub limit: Option<LimitCut> } // latest attempt's
pub struct ProjectExecution { /* … */ #[schema(required)] pub limit: Option<LimitCut> }
pub struct AttemptNotice    { /* … */ #[serde(default, skip_serializing_if = "Option::is_none")]
                              pub limit: Option<LimitCut> }
RunsStore::settle_ended(&self, &AttemptId, reason: String, limit: Option<LimitCut>)
Turns::queue_notice(&self, ThreadId, SendTurn, Notice, limited: Option<(&str, &LimitCut)>) // the cut CLI's kind
```

`queue_notice` writes the row and starts nothing when the thread is idle and either its latest turn
was cut by a limit, or `limited` names the thread's own CLI and the account last seen on it (an unknown
account counts as the same). Every other caller passes `None`. The
row then waits as any waiting message: after the next `Completed` turn, by its Send button, or
with `wake` (B-333).

An attempt with a contract conflict stays `Stopped`, with no `limit`.

The notice's text for a cut attempt replaces "failed: …":

```text
{head} was cut by the account's usage limit{, which resets at <RFC 3339, UTC>}. Nothing is wrong with
the task. Do not start it again unless the person asks: they continue it from its page.
```

- [ ] **Step 1: failing tests**
  - `stops.rs::a_limit_cut_attempt_waits_and_keeps_its_files`: the executor's operation ends with a cut →
    the attempt is `Failed` with that `limit`, its uncommitted files are saved (L4), its scope is free,
    and `TaskProgress` carries the `limit`.
  - `stops.rs::two_cut_executors_do_not_wake_an_idle_planner`: both on the Planner's CLI → the Planner
    has no new operation and two waiting rows.
  - `stops.rs::a_cut_on_another_cli_still_wakes_the_planner`, and so does one on an account no longer signed in.
  - `message_queue.rs::a_thread_cut_by_a_limit_keeps_new_notices_waiting`; its rows are still there
    after the storage is opened again.
- [ ] **Step 2:** run them; they fail. **Step 3:** implement; `watch.rs` passes `ended.limit` on.
- [ ] **Step 4:** the tests pass; `cargo test -p core-runs`, `-p shadows-core --test runs_attempts`,
  `-p shadows --test message_queue`.
- [ ] **Step 5:** amend the queue spec (`docs/core/specs/2026-10-05-message-queue-design.md` §20.3), the
  executors spec, both contracts, `api/`; commit `feat(runs): a task cut by a usage limit waits`.

### B-332 · The next turn says what the person answered

**Owner:** `Turns` composes; `Design` and `Plans` supply their own facts.

**Files:** create `crates/core-db/migrations/0107_answered_at.sql` (`approved_at TEXT` on
`design_vision_proposal`, `design_map_proposal` and `design_roadmap_proposal`, set by the three approvals),
`crates/core-design/src/answers.rs`, `crates/core-plans/src/answers.rs` and
`crates/core-turns/src/answers.rs`; modify `crates/core-turns/src/{prompt.rs,spawn.rs}`.
Test: create `crates/shadows-core/tests/planner_answers.rs`; `crates/core-turns/tests/prompt.rs`.

**Produces:**

```rust
// core-design, served by B-333's route
pub struct Answer { pub kind: AnswerKind, pub id: String, pub label: String, pub approved: bool, pub at: String }
pub enum AnswerKind { Vision, Map, Roadmap, Decision, Plan }
Design::answers_in(conn, thread: &ThreadId, since: Option<&str>) -> Result<Vec<Answer>, StorageError>
Plans::answers_in(conn, thread: &ThreadId, since: Option<&str>) -> Result<Vec<Answer>, StorageError>
// core-turns
Turns::unheard_answers(&self, thread: &ThreadId) -> Result<Vec<Answer>, TurnsError>
PromptParts { /* … */ pub answers: Option<String> }
```

- Only the person's own answers to cards this thread proposed and plan versions it wrote, ordered by `at`,
  then `id`: `approved_agent = 'human'` for the three proposals and a plan version (its time is
  `frozen_at`), the same agent inside `approved_by_json` for a decision, and every decline. Approved mockups already have
  their own block (`planner_delivery_context`) and are not repeated.
- `since` is `started_at` of the thread's latest `Completed` turn whose message is not a slash
  command. With none, it is `None`: every answer.
- `label`: the item id for vision (`B5`), `the map` or the part's title, `the roadmap` or the
  outcome's title, `D3 v1`, and `plan "Accounts" v2`.
- The block goes right after `changes`, and is withheld with it from a slash command:
  `[Shadows] Since your last turn the person approved: B5, B6, B7, the map. Declined: G4.` A part with
  nothing in it is left out, and with no answers there is no block. A designer's, an executor's and an
  AYLUL thread get none.

- [ ] **Step 1: failing tests** in `planner_answers.rs`
  - `the_next_turn_lists_what_the_person_answered`: the exact line above.
  - `an_approval_the_planner_made_is_not_repeated`.
  - `an_answer_given_during_a_turn_is_told_by_the_next`.
  - `an_answer_is_told_again_after_a_turn_that_failed`, and once a turn completes it is gone.
  - `another_conversations_cards_are_not_told`.
  - In `prompt.rs`: `answers_follow_the_changes_and_wait_behind_a_command` (`withholds == true`).
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p core-turns -p core-design -p core-plans`.
- [ ] **Step 5:** in `crates/core-harness/src/prompt.txt`, under "Who approves", add: "Shadows tells you
  what the person approved or declined at the start of your next turn. After proposing cards, end your
  turn; never ask the person to write to you that they approved." Amend the guided-planning and
  planner-context specs, the contracts; commit `feat(turns): tell the Planner what was answered`.

### B-333 · Waiting notices share one turn, and the person can wake the Planner

**Owner:** `Turns`. **Needs:** B-330, B-331, B-332.

**Files:** create `crates/core-turns/src/wake.rs`; modify `queue.rs`, `lib.rs` (`Dequeued`, `send_inner`),
`store/{turn.rs,queue.rs}`; `crates/shadows-http/src/{queue.rs,deadline.rs,openapi.rs}`.
Test: `crates/shadows/tests/message_queue.rs`.

**Produces:**

```rust
/// Starts a turn now with every waiting notice and unheard answer.
Turns::wake(&self, thread: &ThreadId, command_id: String) -> Result<OperationId, TurnsError>
// POST /api/threads/{id}/wake {command_id} -> 200 {operation_id}; THREAD_BUSY while a turn runs
// GET  /api/threads/{id}/unheard           -> 200 Vec<Answer> (Turns::unheard_answers)
struct Dequeued { rows: Vec<(QueuedMessageId, Option<Notice>)>, also: Option<CommandContext> }
```

- **The run:** the waiting rows from the first one, while they are notices without `last_error`, up to
  the person's first message. `send_next` sends the whole run as one turn. A person's message is still
  its own turn, and so is one row sent with Send now. An idle thread's new notice sends the run when it
  belongs to it, else itself.
- **One entry per notice:** `start_turn` takes every row and appends one `UserMessage` entry for each,
  with its own author and card and the same `operation_id`, in `position` order. The prompt is their
  bodies joined by a blank line. The settings are the last notice's.
- **The command** stays `queued:<first row's id>`, and its fingerprint covers every row id.
- **A row that is gone** when `start_turn` takes them refuses the whole transaction with
  `QueuedMessageGone`; `send_next` then reads the queue again, at most three times.
- The new routes get their deadline in `deadline.rs` (`wake` as `POST …/queue` has), and
  `node web/scripts/request-deadlines.mjs` regenerates the web's copy.
- **`wake`** opens with the person's own entry, then the run. Its text is
  `Continue. Your last turn was cut by the usage limit; go on from where it stopped.` when the latest turn
  has a `limit`, else `Go on.` Its settings are the thread's last invocation's; a thread with none is
  `InvalidCommand`. Only a Planner's thread may be woken: an executor's is `InvalidCommand`.

- [ ] **Step 1: failing tests**
  - `three_waiting_notices_start_one_turn`: one operation, three entries in order, an empty queue.
  - `a_persons_message_between_notices_keeps_its_place`: notice, person, notice → three turns in order.
  - `a_notice_taken_by_send_now_is_sent_once`: a row removed between the read and the start → the others
    are sent once each.
  - `wake_after_a_limit_continues_with_the_waiting_notices`: the text above first, then the notices.
  - `wake_is_replayed_by_its_command_id`, and `wake_on_a_busy_thread_is_thread_busy`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with `cargo test -p core-turns`
  and `-p shadows --test message_queue --test turn_command --test request_deadlines --test openapi`.
- [ ] **Step 5:** amend the queue spec §20.3 ("several waiting messages stay separate" now holds for the
  person's), the contracts, `api/`; commit `feat(turns): one turn for waiting notices, and wake`.

### B-334 · The person chooses when a Claude Planner compacts

**Owner:** `Harness`; `shadows-agent` carries the setting.

**Files:** create `crates/core-db/migrations/0108_compact_window.sql` and `crates/core-harness/src/compact.rs`;
modify `crates/shadows-agent/src/{connection.rs,acp/session.rs}`,
`crates/core-harness/src/{setup.rs,sessions.rs,store/preferences.rs,model.rs}`,
`crates/shadows-http/src/{harness.rs,deadline.rs}`. Test: `crates/shadows-agent/src/acp_tests.rs`,
`crates/shadows-core/tests/sessions.rs`, `crates/shadows/tests/harness_choices.rs`.

**Produces:**

```rust
SessionSetup { /* … */ pub compact_window: Option<u32> }
// core-harness; tokens
pub const AUTO_COMPACT: u32 = 400_000;
pub const COMPACT_CHOICES: [u32; 4] = [1_000_000, 500_000, 400_000, 300_000];
pub const COMPACT_BUFFER: u32 = 33_000;
pub struct CompactView { pub chosen: Option<u32>, pub auto: u32, pub choices: Vec<u32>, pub buffer: u32 }
Harness::compact_window(&self, thread: &ThreadId) -> Result<Option<CompactView>, HarnessError>
Harness::set_compact_window(&self, thread: &ThreadId, command_id: String, window: Option<u32>)
    -> Result<CompactView, HarnessError>  // None is Auto
// GET and PUT /api/threads/{id}/session/compact   PUT body { command_id, window: number | null }
```

- **Kept** in a new table `harness_compact(harness_kind, model, window, updated_at)`, keyed by the first two, for the
  thread's current model. Choosing Auto deletes the row. The size is not a turn's setting: nothing is added to
  `SendTurn` or the invocation. A size outside `COMPACT_CHOICES` is `InvalidCommand`.
- **Shown in the conversation.** In the same transaction, the choice appends one `UserMessage` entry by the person, with
  no operation: body `/autocompact 500000` (or `/autocompact auto`), card
  `{ "compact": { "window": 500000, "model": "Opus 5.6" } }`, `window` null for Auto. No entry kind is added, so `API`
  stays 2. It is never sent to the model and wakes nothing. A replay of `command_id` writes no second entry.
- **The CLI never gets this command**, because its own `/autocompact` saves to the person's Claude settings.
  `Turns::send` and `queue` refuse a text that is `/autocompact`, alone or with a value, as `InvalidCommand`:
  "Choose the compaction size in the Context panel."
- **Sent** as `_meta.claudeCode.options.settings.autoCompactWindow`, in the same `settings` object as `permissions`;
  Auto sends 400000. It is Shadows' own number, because the CLI's `"auto"` is 1m for Opus.
- **Applied at the next turn.** A session remembers the size it opened with. When a turn starts and the size for its
  model differs, after a new choice or a change of model, the session is closed and resumed before the
  prompt, by the same check as B-337's account. A running turn is never touched. Shadows never writes the
  person's own Claude settings.
- `None` for a Codex, AYLUL, designer or executor thread; PUT there is `InvalidCommand`.

- [ ] **Step 1: failing tests**
  - `settings_carry_the_window_beside_the_permissions`: both, either alone, none → no `settings` key.
  - `a_planner_starts_at_auto`: 400000 for a new Claude Planner; none for the four other kinds.
  - `a_choice_holds_for_the_model_and_every_planner_on_it`, `auto_forgets_the_choice`, and
    `a_size_not_offered_is_refused` (200000).
  - `a_choice_is_one_entry_in_the_conversation`: the body and card above, no operation, one entry after a replay.
  - `the_cli_never_gets_autocompact`: `send` and `queue` refuse `/autocompact` and `/autocompact 500000`; a sentence that
    mentions it is sent.
  - `a_changed_size_reopens_before_the_next_turn`: the same native session id; a running turn keeps its process;
    an unchanged size keeps it too.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p shadows-agent -p core-harness` and the test files above.
- [ ] **Step 5: live check.** `shadows serve`, a new Planner conversation: `/context` reads `/ 400k`. Choose 300K:
  the next `/context` reads `/ 300k` and the conversation goes on where it was. The probes used
  `--settings`, not the adapter: if the adapter does not pass it on, stop and report.
- [ ] **Step 6:** amend the harness-controls and planner-context specs, contracts, `api/`; commit
  `feat(harness): choose when the Planner compacts`.

### B-335 · `vision_propose` takes a list

**Owner:** `Design`; `shadows-mcp` translates.

**Files:** `crates/core-design/src/{proposals.rs,store/proposals.rs}`,
`crates/shadows-mcp/src/workspace_tools.rs`, `crates/project-state/src/next.rs`,
`crates/core-harness/src/prompt.txt`. Test: `crates/shadows-core/tests/design_vision/proposals.rs`,
`crates/shadows/tests/workspace_mcp.rs`; update the existing callers of `propose_vision`.

**Produces:**

```rust
pub struct VisionPropose { pub command_id: Option<String>, pub items: Vec<VisionProposeItem> }
pub struct VisionProposeItem { action, field, item_id, text, replaces } // today's fields
Design::propose_vision(&self, &Grant, VisionPropose) -> Result<Vec<VisionProposal>, DesignError>
```

- 1 to 20 items, in one transaction, all or none. Each is its own card, entry, row and event, in order.
- A refusal starts with `item <n>: `, counted from 1. Two items that name the same `item_id` or the same
  `replaces` are refused.
- The command's recorded id is the JSON array of proposal ids; a replay answers the same cards in order.
- The old single shape is not kept: `items` is required. Agents read the tool's schema when they connect.
- `prompt.txt` line 69 becomes: "When the person agrees on items, send them all in one vision_propose
  call, one entry per item." `next.rs` suggests `{"items":[{"action":"add","field":…}]}`.

- [ ] **Step 1: failing tests:** `five_items_are_five_cards_from_one_call`;
  `a_bad_item_writes_no_card` (item 3 empty → `item 3: an addition needs text`, no proposal, no entry, and
  the vision counters unchanged); `two_edits_of_one_item_are_refused`;
  `a_replayed_list_answers_the_same_cards` (a Planner and an external grant);
  `zero_and_twenty_one_items_are_refused`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with
  `cargo test -p core-design -p shadows-mcp -p project-state` and the two test files above.
- [ ] **Step 5:** amend the guided-planning and guided-MCP-tools specs and contracts; commit
  `feat(design): propose a list of vision items in one call`.

### B-336 · A plan's usage includes its Planner

**Owner:** `Runs` (`plan_usage`).

**Files:** `crates/core-runs/src/{model.rs,usage.rs,transcript.rs}`. Test:
`crates/shadows-core/tests/runs_attempts/usage.rs`.

**Produces:**

```rust
pub struct PlannerUsage { pub turns: u32, pub spent: Spent, pub partial: bool }
pub struct PlanUsage { /* … */ #[schema(required)] pub planner: Option<PlannerUsage> }
```

- `None` for a version an external agent wrote, or whose conversation is removed.
- **Which turns are a version's:** those that started on the conversation that wrote it and ended (or
  still run) after the version was created, and before the next version that conversation wrote, of any
  plan. So a turn is counted for one version only, and the turn that writes a version counts for it.
- `spent` sums `Transcript::spent` over those turns' times. `read_transcript` takes the thread and
  CLI instead of an `Attempt`. A missing transcript gives unknown tokens, never zero. A turn from
  before a renewed session is not in the file, and is one more `turns` without tokens.
- `total` stays the executors' only.

- [ ] **Step 1: failing tests** with a recorded transcript: `a_plan_counts_its_planners_turns`;
  `a_turn_belongs_to_the_newest_version_written_before_it_ended`;
  `an_external_plan_has_no_planner_usage`; `a_missing_transcript_leaves_the_tokens_unknown`.
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass, with `cargo test -p core-runs`.
- [ ] **Step 5:** contracts, `api/`; commit `feat(runs): a plan's usage includes its Planner`.

---

## Web

### F-207 · The conversation waits for the limit, and Continue

**Needs:** B-330, B-333. **Files:** create `web/src/app/limit-wait.tsx` (the words, the time and the button)
with its test; modify `web/src/api/threads.ts`, `conversation/{turn-state.ts,status-badge.tsx,conversation.tsx}`.

**Produces:** `LimitWait({ limit, cli, pending, error, onContinue })` and
`limitWords(limit, account, now): { text: string; blocked: boolean }`, used by F-208. `account` is
`GET /api/harnesses/{kind}/account`, read when the wait is shown and again when the window gets focus.

| `limit` | Text | Continue |
|---|---|---|
| `reported`, in the future | `Waiting for the limit to reset at 3:20 AM` | disabled, enabled by itself at that time |
| not `reported`, in the future | `Waiting for the limit to reset, probably at 3:20 AM` | enabled |
| in the past | `The limit has reset` | enabled |
| no time | `Waiting for the limit to reset (time unknown)` | enabled |
| another account is signed in now | `You are signed in to another account` | enabled |

The time is local, with the day when it is not today. The badge says "Waiting for limit" in the
warning colours instead of "Failed". The operation event carries no `limit`, so a turn that ends as
`Failed` reads the operations again. Continue calls `wake`, with one command id kept until it is answered.

- [ ] Failing tests: the five rows (an unknown account changes none of the first four); Continue enabled by itself with fake timers; a plain failure still
  says "Failed"; Continue sends one `wake` for two clicks; the bar goes when a new turn starts.
- [ ] Implement, run the web checks, commit `feat(web): wait for a usage limit and continue`.

### F-208 · The task and the plan wait for the limit

**Needs:** B-331, F-207. **Files:** `web/src/api/{runs.ts,project-state.ts}`, `tasks/{use-task-run.ts,task-header.tsx}`,
`workflows/{plan-page.tsx,task-node.tsx}`, `conversation/{dock-executors.tsx,notice-item.tsx}`.

- `attemptLabel` answers "Waiting for limit" for a failed attempt with a `limit`; the plan's nodes, the dock
  and the notice card use it.
- The task's header shows `LimitWait`, and its Continue is `startAttempt(…, withoutSaved: false)`: the
  attempt gets its saved files back. It takes the place of Start. **When the task's chosen executor is
  on another CLI than the cut attempt, Start is shown as usual**; under a disabled Continue the page says
  "Or choose an executor on another provider." A saved-files clash keeps its own panel.
- The plan page says it once for each CLI, above the graph:
  `Claude Code's usage limit stopped T3 and T5.` with the time. It has no button: each task is continued from
  its page.

- [ ] Failing tests: the label; Continue starts with the saved files; another CLI's executor shows Start; a
  clash still shows its panel; two cut tasks on one CLI give one line, on two CLIs two lines.
- [ ] Implement, run the web checks, commit `feat(web): tasks and plans wait for a usage limit`.

### F-210 · Choose when to compact, in the Context panel

**Needs:** B-334. **Files:** create `web/src/app/conversation/compact-choice.tsx` with its test; modify
`conversation/{context-ring.tsx,usage.ts,conversation.tsx,session-commands.ts,use-commands.ts,entry.tsx}`,
`web/src/api/sessions.ts`.

Under the context bar, for a Claude Planner only: **"Auto-compact at"** and a menu, in this order:
`Auto (400K)` with a "Recommended" mark, `1M`, `500K`, `400K`, `300K`, a check on the chosen one.

- The bar and its figures count against the chosen size: `387.6K / 500K`, `78% used`, and
  `79K until auto-compact` (size − 33K − used, never below 0).
- A size the conversation has already passed (used ≥ size − 33K) says "Would compact now" and cannot be chosen,
  as in the Claude app. The one in use stays checked even then.
- Sizes above the model's own window, once a turn has reported it, are left out.
- **In the conversation, as in Claude Code:** a choice shows the person's bubble `/autocompact 500000` and under it the
  line `Auto-compact window for Opus 5.6 set to 500k tokens` (`set to auto (400k tokens)` for Auto). Both are drawn from
  the one entry's card, so they are there after a reload.
- **Typed:** `sessionCommand` takes `/autocompact` beside `/model` and `/effort`, and the `/` menu lists it. Alone it opens
  the panel. It accepts `auto`, `500000`, `500k` and `1m`, in any case; any other value answers
  `Choose auto, 300k, 400k, 500k or 1m.` and sends nothing. A size that would compact now is refused with those words.
- While a turn runs, a choice is saved and the panel says "From the next turn". A refused save puts the old choice
  back and says why.

- [ ] Failing tests: the menu's order and marks; the figures at 387.6K for 500K and 1M; the sizes that would compact
  now; the bubble and its line from an entry, for a size and for Auto; each typed form, a wrong value and the bare
  command; a save during a turn; a refused save; no menu for Codex, AYLUL, designer and executor.
- [ ] Implement, run the web checks, commit `feat(web): choose when the Planner compacts`.

### F-209 · Tell the Planner now, and what it cost

**Needs:** B-332, B-333, B-336. **Files:** create `web/src/app/design/tell-planner.tsx` with its test; modify
`design/{proposal-approval.tsx,use-proposal-approval.ts}`, `conversation/decision-proposal-card.tsx`,
`workflows/plan-page.tsx`, `spent-line.tsx`, `web/src/api/{threads.ts,runs.ts}`.

- A card the person answered, whose id is in the conversation's unheard answers, shows
  "The Planner hears this on its next turn" and a small button "Tell it now" (`wake`). It is hidden while a turn
  runs, and gone once a turn has heard it. An external agent's card has none.
- Under the plan's usage: `Planner: 14 turns · 8.5m cache read · 60k out`, "so far" while `partial`, and
  "tokens unknown" when they are. Nothing when `planner` is null.

- [ ] Failing tests: the line appears after an approval and goes after the turn; one `wake` for two clicks; no
  line on an external card; the three usage forms.
- [ ] Implement, run the web checks, commit `feat(web): tell the Planner now, and show its cost`.

---

## Order

1. **Backend, one builder, in order:** B-337 → B-330 → B-331 → B-332 → B-333, then B-334 (it uses B-337's reopening
   check), B-335, B-336.
2. **Web, one builder, after the backend:** F-207 → F-208 → F-210 → F-209.
3. One whole-branch review, then the full gate once before the PR.

## Live checks before the PR

1. On a disposable project: propose five vision items (one call, five cards), approve them, send "go on":
   the Planner names what was approved without being told.
2. Approve one more card and press "Tell it now".
3. In the Context panel choose 300K, then type `/autocompact auto`; both show in the conversation, and `/context` reads `/ 300k`, then `/ 400k`.
4. The plan page shows the Planner's turns and tokens.
5. The limit: it cannot be forced on a real account. Seed a cut turn and a cut attempt in a disposable
   database, then check the badge, the plan's line, Continue in both places, a second account and a restart. The first
   real limit after the merge is checked and written in the stages file; until then it is listed there
   as not seen live.

## Done when

The Nabd Setup and Accounts brief is run again on the same models at Auto (400K), and the Planner's
cache-read tokens are compared with the first run, with the same corrections found. L1's target is 40%
fewer; this plan expects less at Auto. The numbers go to Mohammed, who then decides whether to run it at
300K or look for more.

## Not in this plan

- Resuming by itself when the limit resets.
- Choosing or switching the account inside Shadows: the person signs in with the CLI.
- A list for `map_propose` and `roadmap_propose` after the first card.
- A compaction size for executors, designers or a Codex Planner (Codex has its own setting; not measured).
