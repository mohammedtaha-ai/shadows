# L1 · Wake the Planner less, and continue after a usage limit: Plan

> **For the builders:** tasks go through this repo's own roles (`docs/backend/AGENTS.md`,
> `docs/frontend/AGENTS.md`), dependent tasks to one builder in one message. Steps use checkboxes.

Status: **approved by Mohammed on 2026-12-23**, not built. Codex reviewed it three times, in place of the leads;
its last two points are in B-330, B-331 and B-333. No further review of the plan. Its tasks are in
`docs/backend/stages.md` (B-330 to B-337) and `docs/frontend/stages.md` (F-207 to F-210).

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
  prompt answered without an error. It happened here on 2026-11-14: a conversation cut in its first turn went
  on in another session, and only because the 423-character request was sent again in full. The provider's
  message was stored as an `AgentMessage`, so "the agent wrote nothing" cannot be read from the entries.
- **A limit spreads.** An executor cut by it notifies the Planner; an idle Planner is woken and is
  cut too (finding 7). So does any other notice: `queue_notice` starts a turn on every idle thread.
- **The turn and its attempt are settled in two writes.** `Turns` records the operation's ending, then `Runs`
  sees it (`watch.rs`) and settles the attempt. A daemon that stops between them finds the attempt
  `Running`, and `settle_running` makes it `Interrupted`: the reason is gone. `settle_ended` also leaves
  `notice_due` at 0, so a stop just after it loses the notice.
- **A lost session is renewed for Claude only.** Claude's adapter answers a lost session with code `-32002`, which
  becomes `SessionNotFound`, and `Harness` opens a new one. Codex (probed on 2026-12-23, 0.177.4) answers
  `thread/resume` with the general code `-32600` and `no rollout found for thread id <id>`, which stays `Rpc`:
  the conversation cannot be opened again.
- **A turn does not keep its chosen plan.** Its entry's refs name the focused plan and task, without the revision;
  `plan` is only in the command's fingerprint.
- **A turn is composed before it is started.** `spawn.rs` reads its facts, then `mark_operation_started` writes
  `started_at`. Something answered between the two is in neither this turn nor "since `started_at`".
- **Queued notices** wait in `queued_message` and are sent one per turn (`Turns::send_next`), only
  after a `Completed` turn. A daemon start sends none.
- **Every turn already carries context blocks** (`Prompt::compose`): changes, planning context, focus,
  plan, stage. None says what the person approved.
- **`task_executor_set` already takes a list** of tasks; nothing to do there.
- **Limits are one row for each CLI** (`harness_limit`, keyed by `harness_kind`), so a second account signed in
  to the same CLI overwrites the first one's figures. Both CLIs say who is signed in: `claude auth status
  --json` (`email`, `orgId`; about 0.5 s, no model call) and Codex's `account/read` (`userId`, `chatgptAccountId`; read here on 2026-12-23, both
  present and `workspaceName` empty).
- **The compaction size is the CLI's setting `autoCompactWindow`**, 100000 to 1000000. Probes on 2026-12-23 with
  Claude Code 2.1.357 and `/context`: 300000 reads `/ 300k`, 500000 reads `/ 500k`, each with a 33k buffer.
  Without it Opus and Haiku read `/ 1m` and Sonnet `/ 400k`. The CLI's own `"auto"` means 1m for Opus, so it
  is not the "Auto (400K)" the Claude app shows. The adapter has no way to change it in a running session.

## Decisions this plan makes

1. **A limit is told by code only**, never by text: `errorKind == "rate_limit"`, or
   `usageLimitExceeded`. A short provider throttle carries the same Claude code; it is shown the same
   way with an unknown reset time, so Continue is enabled at once. It also holds automatic work until the
   person continues: safe, and rare, since the CLI retries a short throttle itself before it gives up.
2. **`Failed` stays the stored state**, with a new nullable `limit` beside it. No enum value is added,
   so `API` stays 2, and an old reader still sees a failure.
3. **Continue is disabled only on a time the provider gave for this cut** (`reported: true`), and only while the
   same account is signed in. A time taken from the stored windows, even full ones, is shown as an estimate and never disables the button: two
   full windows do not say which of them cut the turn. The server refuses nothing the person presses.
4. **Limits are kept for each account of a CLI** (B-337). Signing in to another account frees the work at once:
   Continue is enabled, and the first account's figures are still there when it comes back. Shadows keeps
   a hash as the account's key, never its email. An account that gives no stable id is unknown, not guessed.
   **While an account waits, Shadows starts nothing on it by itself** (B-331), whatever the reason to: any
   notice, a returned check, a question to an executor. The person's own actions always go through, and so does
   what the Planner starts inside a turn the person began after the cut: pressing Continue once is enough.
5. **No waiting window for an idle Planner** (item 2 said "or within a short window"). It would join
   one wake in 70 and needs a timer that survives a restart. Only notices already waiting are joined.
6. **Answers are read, not queued** (item 1 said "queues a short fact"). Each turn reads what the
   person answered and no completed turn has carried yet. What a turn carried is recorded by id with that
   turn, and counts as heard only when it completes, as the approved mockups already do.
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
  `npm run typecheck`, `npm run lint`. The tests follow "Tests" in `CLAUDE.md`: a named test that would only
  repeat another, or match a text, is left out.

## Review focus

1. A conversation cut in its **first** turn: Continue carries the person's own request, whether or not the
   session can be resumed (B-333).
2. **T5 is cut, then T6 succeeds**, the Planner idle and never cut itself: no Planner turn starts, and both notices
   are still there (B-331). The daemon stops between the turn's ending and the attempt's: still "waiting for the
   limit" after the restart.
3. A person's **Send now** takes a notice while a joined turn is starting: no notice is sent twice, and
   none is left behind (B-333).
4. An approval given **after a turn's message was composed and before it started**, or before a turn that fails: the next turn
   that completes hears it (B-332).
5. One bad item in a **list of vision cards**: no card is written, and the refusal names the item (B-335).
6. The person **signs in to another account, then back to the one that waits**, with no turn between: a notice that
   arrives then starts nothing (B-331), and a turn is always counted for the account it ran on (B-337).
7. The size is changed **while a turn runs**: the turn is not touched, and the next one uses it (B-334).
8. **Continue, then the Planner starts a task in that same turn**: it starts (B-333). A notice's turn that was already
   on its way when the limit came gets no such right (B-331).

---

## Backend

### B-337 · Limits belong to an account

**Owner:** `Harness`; `shadows-agent` reads the CLI's answer. **Built first:** B-330 needs it.

**Files:**
- Create: `crates/core-db/migrations/0105_account_limits.sql`, `crates/shadows-agent/src/account.rs`,
  `crates/core-harness/src/account.rs`
- Modify: `crates/shadows-agent/src/{lib.rs,claude.rs,codex.rs,connection.rs,codex/session.rs}`,
  `crates/shadows-agent/Cargo.toml` and `Cargo.lock` (`sha2`, already a workspace dependency),
  `crates/core-harness/src/{access.rs,lib.rs,model.rs,sessions.rs,live.rs,store/limits.rs,store/invocations.rs}`,
  `crates/core-turns/src/{lib.rs,turn.rs,spawn.rs}`,
  `crates/shadows-http/src/{harness.rs,routes/core.rs,deadline.rs}`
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

- **The key** is the SHA-256, in hex, of the CLI's kind and: for Claude `email` and `orgId`, when `authMethod` is
  `claude.ai` and `apiProvider` is `firstParty`; for Codex `userId` and `workspaceRouting.chatgptAccountId`, both at the
  top of `account/read`'s result. **Both parts or no key:** an API key, a cloud provider, a missing part,
  signed out, unreadable or late is `None`. A changed email makes a new key, which only starts new figures. An AYLUL thread's key is its provider's slug.
  The email is never stored, logged or served.
- **The Claude check** runs the configured executable with `auth status --json` through `shadows-process`, with
  the environment the adapter gets.
- **The Codex check** costs about 2.5 s on a new process, so a turn on an open session asks the thread's own
  connection: that is the account its work runs on. A new process is asked only by `current_account` (the route and
  `must_wait`), and when a turn starts on an open session whose account waits: a different answer closes the
  session and resumes it under the new login. A login changed in a terminal is otherwise noticed when the session
  next opens.
- **The table** `harness_limit` is made again with the key `(harness_kind, account)`; its old rows are dropped.
  An unknown account has its own row, `''`. A new table `harness_account(harness_kind PRIMARY KEY, account,
  seen_at)` keeps the last one seen (every `current_account` writes it), whose limits `Harness::list` and `limits_of` answer.
- **When a turn starts**, the account is read beside opening the session. If the session was opened under another
  known account it is closed and resumed, so the CLI reads the new login. An executor's is read when it opens.
  The account is kept with the turn, in a new column `agent_invocation.account`.

- [ ] **Step 1: failing tests**
  - `two_accounts_have_two_keys`: same email with two `orgId`s, and two emails, all differ; the same twice is equal; one
    Codex user in two workspaces differs, and a changed `workspaceName` does not.
  - `an_account_without_a_stable_id_is_unknown`: API key, cloud provider, and each part missing → `None`.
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
- Create: `crates/core-db/migrations/0106_limit_cut.sql`, `crates/core-harness/src/wait.rs`
- Modify: `crates/shadows-agent/src/{acp.rs,connection.rs}`, `acp/connection.rs` (`from_rpc`),
  `codex/prompt.rs` (`dispatch`), `events/limits.rs`; `crates/core-operations/src/store/lifecycle.rs`
  (`failed_in`) and its reads; `crates/core-turns/src/{model.rs,lib.rs,turn.rs,queue.rs}`,
  `store/{operation.rs,turn.rs}`; `crates/core-harness/src/{access.rs,model.rs,store/limits.rs,store/invocations.rs}`;
  `crates/core-harness/src/lib.rs`; `crates/shadows-agent/src/events.rs`; `crates/core-turns/src/{record.rs,testing.rs}`;
  `crates/shadows-core/src/testing/{mod.rs,turn.rs}`; the callers that name `BegunBy`: `crates/core-runs/src/{start.rs,message.rs,planner.rs,amend.rs,checks.rs}`,
  `crates/core-messages/src/deliveries.rs`
- Test: `crates/shadows-agent/src/acp_tests.rs`, the test modules of `codex/prompt.rs` and
  `events/limits.rs`, `crates/shadows-core/tests/operation_lifecycle.rs`

**Produces:**

```rust
// shadows-agent: events/limits.rs, served
pub struct LimitCut {
    pub resets_at: Option<i64>, // Unix seconds
    pub reported: bool,         // the provider gave this time for this cut; false is an estimate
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
/// Who a turn acts for. Recorded with the turn, never worked out from its times.
pub enum BegunBy { Person, Shadows }
Turns::send_with_default_effort(&self, ThreadId, SendTurn, BegunBy) -> Result<OperationId, TurnsError>
```

`limit_cut`'s rule, in order: `rejected_until` later than `now` → that time, `reported: true`, the only way to
`true`. Else an estimate from **that account's** stored windows that reset after `now`: with any at 1.0 or
more, the latest reset among those, since all of them must reset; else the one with the highest utilization
from 0.9. Else no time. An unknown account uses no stored window.

The migration adds `limit_json TEXT` to `operation` and to `run_attempts` (used by B-331), and a table
`account_wait(harness_kind, account, operation_id, limit_json, cut_at)` keyed by the first two. It also adds
`begun_by TEXT` (`person` or `shadows`) to `agent_invocation`, written by `start_turn` with the `Pending` operation.

**Who began a turn:** `Person` for a message, Send, `wake` and Continue, and for an executor the person started.
`Shadows` for a notice, a returned check, an AYLUL delivery and an executor an external agent started. An executor
or a question that the Planner starts takes the `begun_by` of the Planner's own turn. An old turn has none, and
counts as `Shadows`.

**The account's wait** is written in the transaction that records the cut turn's ending
(`Harness::begin_wait_in`), and removed in the one that completes a turn **the person began after the cut** on that
account (`Harness::end_wait_in`): `begun_by` is `person` **and** the operation's `created_at`, written with
`Pending`, is later than `cut_at`. `started_at` is not used: a notice's turn can be `Pending` before the cut and
`Running` after it. Time passing does not remove
it. A new cut on the same account writes a later `cut_at`.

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
    0.97 with seven-day 0.92 → the five-hour time; five-hour 1.0 alone → its time; **both at 1.0 → the seven-day
    time**; every one of these `reported: false`; five-hour 0.5 → `None`; a window already past → `None`; another account's full window → `None`.
  - `operation_lifecycle.rs::an_account_waits_until_a_later_turn_completes`: a turn running since before the cut
    completes → still waits; **a notice's turn `Pending` before the cut and `Running` after it completes → still
    waits**; the person's, created after it → free; the time passes → still waits; another account → free.
- [ ] **Step 2:** run them; they fail on the missing variant, method and column.
- [ ] **Step 3: implement.** `accept` keeps the turn's latest `rejected_until`. `watch_turn` handles
  `UsageLimit` with its own arm: `limit_cut`, then the failed ending with the cut. The adapter
  is closed, so the next turn resumes with whoever is signed in then. A new session's id is recorded on `UsageLimit` as on success; move that rule
  to a private function `keeps_session(&answer)` with a unit test for `Ended`, `UsageLimit` (both
  true) and `Closed` (false).
- [ ] **Step 4:** the tests pass; `cargo test -p shadows-agent -p core-turns -p core-harness -p core-operations`.
- [ ] **Step 5:** amend `docs/core/specs/2026-09-24-harness-controls-design.md` (limits) and the four
  contracts; commit `feat(turns): tell a usage limit from a failure`.

### B-331 · While an account waits, Shadows starts nothing on it

**Owners:** `Turns` (notices), `Runs` (attempts, and what it sends to executors). **Needs:** B-330.

**Files:** modify `crates/core-harness/src/wait.rs`,
`crates/core-runs/src/{model.rs,watch.rs,notify.rs,checks.rs,message.rs,planner.rs,amend.rs}`,
`crates/core-runs/src/store/{conflict.rs,mod.rs,recover.rs}`; `crates/core-operations/src/lib.rs`;
`crates/core-turns/src/{queue.rs,lib.rs,record.rs,error.rs,store/turn.rs}`; `crates/core-runs/src/error.rs`;
`crates/shadows-core/src/error.rs`. Test: `crates/shadows-core/tests/runs_attempts/stops.rs`,
`crates/shadows/tests/message_queue.rs`.

**Produces:**

```rust
pub struct Attempt          { /* … */ #[schema(required)] pub limit: Option<LimitCut> }
pub struct TaskProgress     { /* … */ #[schema(required)] pub limit: Option<LimitCut> } // latest attempt's
pub struct ProjectExecution { /* … */ #[schema(required)] pub limit: Option<LimitCut> }
pub struct AttemptNotice    { /* … */ #[serde(default, skip_serializing_if = "Option::is_none")]
                              pub limit: Option<LimitCut> }
RunsStore::settle_ended(&self, &AttemptId, reason: String, limit: Option<LimitCut>)
Operations::limit_in(conn, &OperationId) -> Result<Option<LimitCut>, StorageError>
// Harness: whether work Shadows or an agent starts must wait on `kind`'s account.
Harness::must_wait(&self, kind: &str, asked_by: Option<&OperationId>)
    -> Result<Option<LimitCut>, HarnessError>
Harness::waits_in(conn, kind: &str, account: Option<&AccountKey>) -> Result<Option<LimitCut>, StorageError>
TurnsError::AccountWaits(LimitCut)
```

**The account that counts is the one the work would run on, never the one last seen.**
- *Notices:* the turn is prepared as any other. It opens the session, reads the current account beside it (B-337)
  and reopens on a change. Then `start_turn`, for a turn Shadows starts, asks `waits_in` for **that** account in its own
  transaction, and refuses with `AccountWaits` before anything is written or sent. The row stays waiting, with
  no `last_error`. No check runs for a notice whose conversation is busy.
- *`Runs`:* `must_wait` asks `current_account` first, then `waits_in`. It runs before an attempt, a return or a question
  is recorded, all rare, so half a second there is no cost.
- Between the read and the prompt someone can still change the login in a terminal. That turn runs as one the
  person's change let through; if it is cut, the account waits as after any cut.

**A turn the person began may work.** `must_wait` answers `None` when `asked_by`, the Planner's running turn, is one the
person began after the cut on that same account, by B-330's rule (`begun_by` and `created_at`). Its tool
call is itself the proof that the model answers, since the call comes from the model. So Continue → the Planner
reads the outcomes → `task_start` works at once. It stops working when a newer cut comes. A Planner on another CLI
or account proves nothing about this one: its `task_start` is refused, and the person starts the task or continues
one there first. The account itself still leaves the wait only as B-330 says, so unrelated notices stay held.

| Path | While that account waits |
|---|---|
| `Turns::queue_notice`, any notice, an idle thread | The row is written; nothing starts |
| `Turns::send_next` after a `Completed` turn | Notices stay; a person's own queued message is sent |
| A failed check returned to its executor (`checks.rs`) | Not returned; the Planner's notice is written as after the last return |
| A question or an addition to an executor (`message.rs`, `amend.rs`) | Not sent; answered at once with the reason below, unless the person's turn asks |
| `task_start` by the Planner | Refused with the reason below, nothing recorded; allowed inside the person's turn |
| `task_start` by an external agent | Refused with the reason below: it has no turn of ours to prove anything |
| A person's message, Start, Continue, Send, or wake | Always goes through |

The reason: `{CLI}'s account waits for its usage limit{ until <RFC 3339, UTC>}. Only the person continues work
on it.` Another CLI or another account goes on as today. Held rows are sent by the next automatic start once
the account is free, after the next `Completed` turn of that conversation, by their Send button, or with
`wake` (B-333).

**Recovery.** `settle_running` first reads each running attempt's operation with `Operations::limit_in`. With a
cut, and no conflict, the attempt becomes `Failed` with that `limit` and the operation's reason, never
`Interrupted`; its scope goes through the same L4 save as the others. `settle_ended` sets `notice_due = 1`
when there is no conflict, as `settle_running` does, so a stop before the notice is queued does not lose it.
A daemon that dies before the turn's ending is written cannot know of the limit: that stays `Interrupted`.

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
  - `stops.rs::a_success_after_a_cut_does_not_wake_the_planner`: T5 cut, then T6 commits, then T7 cut; the Planner
    idle, its last turn `Completed` → no new operation, three waiting rows in order.
  - `stops.rs::nothing_automatic_starts_on_a_waiting_account`: a failed check is not returned, a question is answered
    with the reason, the Planner's `task_start` is refused; the person's Start runs.
  - `stops.rs::only_a_turn_the_person_began_after_the_cut_may_work`, on `must_wait` with seeded turns: the person's,
    created after the cut → `None`; the same after a newer cut → waits; the person's created before it → waits; a
    notice's `Pending` before it and `Running` after → waits; on another account or CLI → waits; no turn → waits.
  - `stops.rs::going_back_to_the_waiting_account_starts_nothing`: A waits, B was the last account seen, the CLI now
    answers A, a notice arrives → `AccountWaits`, no operation, the row waits without an error, nothing sent; the CLI
    answering B → it starts.
  - `stops.rs::a_stop_between_the_turn_and_the_attempt_keeps_the_limit`: write the operation's ending with a cut, leave the
    attempt `Running`, run recovery → `Failed` with the `limit`, files saved, notice waiting, no Planner turn. With
    no cut on the operation → `Interrupted`, as today.
  - `stops.rs::a_notice_not_yet_queued_is_queued_after_a_restart`.
  - `stops.rs::a_cut_on_another_cli_still_wakes_the_planner`, and so does one on an account no longer signed in.
  - `message_queue.rs::a_thread_cut_by_a_limit_keeps_new_notices_waiting`; its rows are still there
    after the storage is opened again.
- [ ] **Step 2:** run them; they fail. **Step 3:** implement; `watch.rs` passes `ended.limit` on. A new
  automatic path must ask the same rule: say so in both contracts' `traps`.
- [ ] **Step 4:** the tests pass; `cargo test -p core-runs`, `-p shadows-core --test runs_attempts`,
  `-p shadows --test message_queue`.
- [ ] **Step 5:** amend the queue spec (`docs/core/specs/2026-10-05-message-queue-design.md` §20.3), the
  executors spec, both contracts, `api/`; commit `feat(runs): start nothing by itself on an account that waits`.

### B-332 · The next turn says what the person answered

**Owner:** `Turns` composes; `Design` and `Plans` supply their own facts.

**Files:** create `crates/core-db/migrations/0107_answered_at.sql` (`approved_at TEXT` on
`design_vision_proposal`, `design_map_proposal` and `design_roadmap_proposal`, set by the three approvals),
`crates/core-design/src/answers.rs`, `crates/core-plans/src/answers.rs` and
`crates/core-turns/src/answers.rs`; modify `crates/core-turns/src/{lib.rs,prompt.rs,spawn.rs,store/operation.rs}`,
`crates/core-design/src/lib.rs`, `crates/core-design/src/store/{proposal_approval.rs,map_approval.rs,roadmap_approval.rs}`,
`crates/core-plans/src/lib.rs`, `crates/core-harness/src/prompt.txt`.
The migration also makes `turn_answer(operation_id, kind, id, version)`, keyed by all four.
Test: create `crates/shadows-core/tests/planner_answers.rs`; `crates/core-turns/tests/prompt.rs`.

**Produces:**

```rust
// core-design, served by B-333's route
pub struct Answer { pub kind: AnswerKind, pub id: String, pub version: i64, pub label: String, pub approved: bool, pub at: String }
pub enum AnswerKind { Vision, Map, Roadmap, Decision, Plan }
Design::answers_in(conn, thread: &ThreadId) -> Result<Vec<Answer>, StorageError>
Plans::answers_in(conn, thread: &ThreadId) -> Result<Vec<Answer>, StorageError>
// core-turns
Turns::unheard_answers(&self, thread: &ThreadId) -> Result<Vec<Answer>, TurnsError>
PromptParts { /* … */ pub answers: Option<String> }
```

- Only the person's own answers to cards this thread proposed and plan versions it wrote, ordered by `at`,
  then `id`: `approved_agent = 'human'` for the three proposals and a plan version (its time is
  `frozen_at`), the same agent inside `approved_by_json` for a decision, and every decline. Approved mockups already have
  their own block (`planner_delivery_context`) and are not repeated.
- **Unheard** is every such answer whose `(kind, id, version)` is in no `turn_answer` row of a `Completed` turn of this
  thread. `version` is the decision's or the plan's, else 0. No time is compared.
- **What a turn carried is what was read for it.** `spawn.rs` reads the answers once, composes the block from that
  list, and writes that same list to `turn_answer` before the prompt goes out. An answer given after the read is in no
  row, so the next turn carries it. If the write fails, the block is left out. A slash command writes none.
  A turn that fails, is stopped or interrupted leaves its rows, which do not count.
- Answers from before the migration are test data: a proposal's has no `approved_at` and is skipped, and old
  decisions and plans are listed once.
- `label`: the item id for vision (`B5`), `the map` or the part's title, `the roadmap` or the
  outcome's title, `D3 v1`, and `plan "Accounts" v2`.
- The block goes right after `changes`, and is withheld with it from a slash command:
  `[Shadows] Since your last turn the person approved: B5, B6, B7, the map. Declined: G4.` A part with
  nothing in it is left out, and with no answers there is no block. A designer's, an executor's and an
  AYLUL thread get none.

- [ ] **Step 1: failing tests** in `planner_answers.rs`
  - `the_next_turn_lists_what_the_person_answered`: the exact line above.
  - `an_approval_the_planner_made_is_not_repeated`.
  - `an_answer_given_between_the_read_and_the_start_is_told_by_the_next`: approve after the block is composed and before
    `mark_operation_started`, with the store's test gate; that turn completes; the next one lists it.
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

**Files:** create `crates/core-turns/src/wake.rs`; modify `queue.rs`, `record.rs`, `lib.rs` (`Dequeued`, `send_inner`),
`store/{turn.rs,queue.rs}`; `crates/shadows-agent/src/codex/{session.rs,connection.rs}`;
`crates/core-harness/src/store/invocations.rs`; `crates/shadows-http/src/{queue.rs,routes/core.rs,deadline.rs,openapi.rs}`;
`crates/shadows-core/src/lib.rs`. Create `crates/core-db/migrations/0108_turn_request.sql` (`focus_json` and `plan_id` on `agent_invocation`).
Test: `crates/shadows/tests/message_queue.rs`, `crates/shadows-core/tests/native_codex.rs`.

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
  has a `limit`, else `Go on.` The entry's card is `{ "continues": <that turn's operation id> }`. Its settings are the thread's last invocation's; a thread with none is
  `InvalidCommand`. Only a Planner's thread may be woken: an executor's is `InvalidCommand`.

- **A continued request is always sent again.** After a limit, the prompt also carries the message that was cut, as a
  context block after the person's text: `[Shadows] The request the limit cut, in full:` and its body, with its
  images attached again. Shadows cannot prove that the provider kept it, and the model is told
  `If you already did part of it, do not repeat that part.` When the cut turn was itself a Continue, the chain
  of `continues` is followed to the first request. A cut turn that carried notices sends those bodies again.
- **With what it pointed at.** `start_turn` keeps each turn's `focus` and `plan` on its invocation, and Continue starts its
  turn with the first request's, so "finish this one" still has its task, revision and plan, by the blocks that
  exist today. If the task or the plan is gone since, that block is left out and the text says
  `The task it pointed at is no longer in that plan.` or `The plan it chose is gone.`
- **When the session is lost**, both CLIs go on in a new one: the planning context, this request and what it pointed at
  are what it starts from. Claude does so today. For Codex, `start_session` answers `SessionNotFound(id)` only when
  all of these hold: the request was `thread/resume`, the code is `-32600`, and the message is exactly
  `no rollout found for thread id <the id Shadows sent>`. Codex gives no code of its own for it, so this one case reads
  the text; the test below runs against the real CLI and fails if a new version words it differently. Any other
  failure to resume, on either CLI, fails the opening as today: no turn is recorded, the waiting state and the
  button stay, and the error is shown beside it.

- [ ] **Step 1: failing tests**
  - `continue_carries_the_request_that_was_cut`: a first turn cut before any answer → the prompt's blocks hold the
    person's whole text and image; cut twice → the first request, once; cut notices → their bodies.
  - `the_planner_starts_tasks_inside_the_first_continue`: the account waits, `wake` begins a turn, its `task_start`
    runs T6 and its question reaches an executor, both `begun_by` the person, while a notice for another
    conversation on that account still waits; a newer cut during that turn → its next `task_start` is refused.
  - `continue_keeps_the_focus_and_the_plan`: a request "finish this" with each → the same blocks on Continue, also
    after a restart; a task removed since → the sentence, and the turn still starts.
  - `continue_works_when_the_session_is_gone`: `SessionNotFound` → a new session, the same blocks.
  - `native_codex.rs::a_missing_codex_thread_is_session_not_found`, against the installed CLI with a random id and no
    model call; another `-32600` ("invalid session id") and another id in the text stay `Rpc`.
  - `a_failed_resume_keeps_the_wait`: no operation, the previous turn's `limit` still the latest.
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

**Files:** create `crates/core-db/migrations/0109_compact_window.sql` and `crates/core-harness/src/compact.rs`;
modify `crates/shadows-agent/src/{connection.rs,acp/session.rs}`,
`crates/core-harness/src/{lib.rs,setup.rs,sessions.rs,live.rs,store/preferences.rs,model.rs}`,
`crates/core-turns/src/{lib.rs,queue.rs}` (the refusal of `/autocompact`),
`crates/shadows-http/src/{harness.rs,routes/core.rs,deadline.rs}`. Test: `crates/shadows-agent/src/acp_tests.rs`,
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

**Files:** `crates/shadows-agent/src/transcript.rs`, `crates/core-runs/src/{model.rs,usage.rs,transcript.rs}`. Test:
`crates/shadows-core/tests/runs_attempts/usage.rs`.

**Produces:**

```rust
pub struct PlannerShare { pub turns: u32, pub spent: Spent }
pub struct PlannerUsage {
    pub direct: PlannerShare,    // turns that named this plan and no other
    pub estimated: PlannerShare, // turns that named none, after one that was this plan's
    pub shared: PlannerShare,    // turns that named this plan and others
    pub general: PlannerShare,   // the conversation's turns before any plan: vision, map, roadmap
    pub unknown_turns: u32,      // the conversation's turns with no readable transcript
    pub partial: bool,
}
pub struct PlanUsage { /* … */ #[schema(required)] pub planner: Option<PlannerUsage> }
// shadows-agent
Transcript::plans_named(&self, from: i128, to: Option<i128>) -> BTreeSet<String>
```

- **By evidence, not by time.** A turn names a plan when one of its Shadows tool calls has its `workflow_id` or `plan_id`
  in the recorded input (`plans_named`), when a notice it carried has it, when the person's focus points at it, or
  when it wrote a version (`written_by_operation`). A `workflow_id` counts for its plan, so all versions of a plan
  are one: the page says "Planner on this plan, all versions".
- A turn that named no plan ("yes, go on") is an estimate for the plan of the conversation's last `direct` turn before
  it; after a `shared` one, or before any, it is `general`. Going back to an earlier plan is therefore counted for
  that plan.
- `planner` is `None` for a plan an external agent wrote, or whose conversation is removed. A session renewed
  after it expired has a new file: its earlier turns are `unknown_turns`, never zero tokens.
- `spent` sums `Transcript::spent` over each turn's own time. `read_transcript` takes the thread and CLI instead of
  an `Attempt`. `total` stays the executors' only, and `shared` and `general` are never added to a plan's sum.
- A project-wide total is not served here: L5's map is its first user.

- [ ] **Step 1: failing tests** with a recorded transcript: `a_turn_counts_for_the_plan_it_named`;
  `going_back_to_an_earlier_plan_counts_for_it` (Accounts, Router, Accounts); `a_turn_that_named_two_plans_is_shared`;
  `a_plain_reply_is_an_estimate`; `turns_before_any_plan_are_general`;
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
| not `reported`, in the future | `Waiting for the limit to reset, estimated at 3:20 AM` | enabled |
| in the past | `The waiting time is over. You can try again.` | enabled |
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
- The plan page says it once for each CLI **and account** (`limit.account`), above the graph:
  `Claude Code's usage limit stopped T3 and T5.` with the time. A line for an account no longer signed in ends with
  `(another account)`; unknown accounts of one CLI share a line. It has no button: each task is continued from
  its page.

- [ ] Failing tests: the label; Continue starts with the saved files; another CLI's executor shows Start; a
  clash still shows its panel; two cut tasks on one account give one line; on two
  accounts of one CLI, or on two CLIs, two lines.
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
- Under the plan's usage: `Planner on this plan, all versions: 14 turns · 8.5m cache read · 60k out`, "so far" while `partial`.
  Opened, it lists the rest that is not zero, each on its line: `Estimated`, `Shared with other plans`,
  `Before any plan`, `Unknown: 3 turns`. Only `direct` is in the first line. Nothing when `planner` is null.

- [ ] Failing tests: the line appears after an approval and goes after the turn; one `wake` for two clicks; no
  line on an external card; the usage closed, opened, partial and null.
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
   database, then check the badge, the plan's line, Continue in both places, a notice that arrives while the
   account waits, a task the Planner starts in the first Continue, a second account and a restart. The first
   real limit after the merge is checked and written in the stages file; until then it is listed there
   as not seen live.

## Done when

The tasks being built does not reach L1's target. **The 40% stays open in the stages file until a run
shows it, or Mohammed changes it**; this plan expects less at Auto (400K).

**What the first run can be compared with.** The 28.0M cache-read tokens of finding 32 are the Planner **and** the
designer together, at the end of day 1, with Setup done and 4 of 9 Accounts tasks. Its transcripts were in a
container and are not on this machine, so the Planner's part of that figure cannot be taken out. Only finding 15
is the Planner alone over a whole scope: **Setup, 6 tasks: 75 model calls, 8.48M cache read, context 204k.**

1. Run the Nabd brief again through **Setup only**, same models and efforts, at Auto, and compare with that line:
   40% fewer is 5.09M or less. It measures the notices, the answers and the card lists, and does not by itself
   show L1's target, which was set for Setup and Accounts.
2. Setup stayed near 204k, so Auto (400K) never compacts in it: Setup measures the other items, not the size. For the
   size, run the same Accounts brief twice, at 1M and at 300K, if Mohammed wants to spend it. Both start from one
   saved state taken after Setup: the project folder with its Git history, Shadows' data folder, and the
   Planner's own transcript, so its context is the same size too.

Taken from the Planner's transcript, and only its own, for each run: cache read, cache write, input and output,
model calls, compactions with the cost of each summary, rounds of correction sent to executors, tasks done, and
the time from start to the last task done. One run differs from the next, so a difference under 10% is called
no difference. A saving with more correction rounds, or fewer tasks done, is reported as such, not as reached.

## Not in this plan

- Resuming by itself when the limit resets.
- Choosing or switching the account inside Shadows: the person signs in with the CLI.
- A list for `map_propose` and `roadmap_propose` after the first card.
- A compaction size for executors, designers or a Codex Planner (Codex has its own setting; not measured).
