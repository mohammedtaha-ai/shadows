# L1 · Wake the Planner less, and continue after a usage limit: Plan

> **For the builders:** tasks go through this repo's own roles (`docs/backend/AGENTS.md`,
> `docs/frontend/AGENTS.md`), dependent tasks to one builder in one message. Steps use checkboxes.

Status: **draft, 2026-12-23**. It waits for Codex's review, then Mohammed's approval. Its tasks are in
no stages file until then.

**Goal:** the Planner's conversation costs at least 40% fewer cache-read tokens, and work cut by a
provider's usage limit shows that it waits and goes on with one press.

**Architecture:** no new service. `shadows-agent` names a limit by the CLI's own code; `Turns` stores
it on the turn, holds and joins waiting notices, and has one new method, `wake`; `Runs` copies the cut
to the attempt and adds the Planner's spend to `plan_usage`; `Design` and `Plans` say what the person
answered; `Harness` gives a Claude Planner a 200k compaction window.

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
| What does a smaller compaction window save? | Simulated: 200k saves 43 to 48% with 7 or 8 compactions in all; 150k saves 51 to 57% with 12 to 17; 250k saves 34 to 40% |

So **the four items decided on 2026-12-21 do not reach 40% by themselves**: the cost is the size of
the context at each model call, more than the number of wakes. `vision_propose` was not measurable
here; the Nabd run made 31 such calls. The simulation compacts to 45k or 70k and does not count the
summary's own cost. Task B-334 adds the window. The rerun of the Nabd brief is what decides.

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

## Decisions this plan makes

1. **A limit is told by code only**, never by text: `errorKind == "rate_limit"`, or
   `usageLimitExceeded`. A short provider throttle carries the same Claude code; it is shown the same
   way with an unknown reset time, so Continue is enabled at once.
2. **`Failed` stays the stored state**, with a new nullable `limit` beside it. No enum value is added,
   so `API` stays 2, and an old reader still sees a failure.
3. **Continue is disabled only on a time the provider gave for this cut** (`reported: true`). A time
   taken from the stored windows is shown as "probably" and never disables the button. The server
   refuses nothing: pressing too early costs one refused call.
4. **The limit stays keyed by CLI, not by account.** Shadows signs in one account per CLI here. Two
   accounts on one CLI would share a row; that is named as a limit of L1.
5. **No waiting window for an idle Planner** (item 2 said "or within a short window"). It would join
   one wake in 70 and needs a timer that survives a restart. Only notices already waiting are joined.
6. **Answers are read, not queued** (item 1 said "queues a short fact"). Each turn reads what the
   person answered since the last turn that heard it. Nothing new is stored to deliver, and a
   restart loses nothing.
7. **New: a 200k compaction window for a Claude Planner** (B-334). It was not in L1. Risk: more is
   summarised, so a detail said early may be lost sooner; plans, the vision, decisions and reports
   stay readable through Shadows' tools, and the planning context is sent again after a compaction.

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

---

## Backend

### B-330 · A turn cut by a usage limit says so

**Owners:** `shadows-agent`, `Operations` (the row), `Turns` (the ending), `Harness` (the windows).

**Files:**
- Create: `crates/core-db/migrations/0105_limit_cut.sql`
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
}
impl AccountLimits {
    /// `resetsAt` of a report whose `status` is "rejected".
    pub fn rejected_until(rate_limit: &Value) -> Option<i64>;
}
// both error types get the variant; the text is the provider's message
AcpError::UsageLimit(String)
ConnectionError::UsageLimit(String)
// Harness
pub async fn limit_cut(&self, kind: &str, rejected_until: Option<i64>, now: i64)
    -> Result<LimitCut, StorageError>;
// core-turns
pub struct Operation { /* … */ #[schema(required)] pub limit: Option<LimitCut> }
```

`limit_cut`'s rule, in order: `rejected_until` later than `now` → that time, `reported: true`. Else,
of the stored windows that reset after `now` with `utilization >= 0.9`, the one with the highest
utilization → its time, `reported` only when its utilization is at least 1.0. Else
`{ resets_at: None, reported: false }`.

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
    five-hour 0.5 → `None`; a window already past → `None`.
- [ ] **Step 2:** run them; they fail on the missing variant, method and column.
- [ ] **Step 3: implement.** `accept` keeps the turn's latest `rejected_until`. `watch_turn` handles
  `UsageLimit` with its own arm: `limit_cut`, then the failed ending with the cut. The adapter is
  kept, as for `Rpc`. A new session's id is recorded on `UsageLimit` as on success; move that rule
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
Turns::queue_notice(&self, ThreadId, SendTurn, Notice, limited: Option<&str>) // the cut CLI's kind
```

`queue_notice` writes the row and starts nothing when the thread is idle and either its latest turn
was cut by a limit, or `limited` names the thread's own CLI. Every other caller passes `None`. The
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
  - `stops.rs::a_cut_on_another_cli_still_wakes_the_planner`.
  - `message_queue.rs::a_thread_cut_by_a_limit_keeps_new_notices_waiting`; its rows are still there
    after the storage is opened again.
- [ ] **Step 2:** run them; they fail. **Step 3:** implement; `watch.rs` passes `ended.limit` on.
- [ ] **Step 4:** the tests pass; `cargo test -p core-runs`, `-p shadows-core --test runs_attempts`,
  `-p shadows --test message_queue`.
- [ ] **Step 5:** amend the queue spec (`docs/core/specs/2026-10-05-message-queue-design.md` §20.3), the
  executors spec, both contracts, `api/`; commit `feat(runs): a task cut by a usage limit waits`.

### B-332 · The next turn says what the person answered

**Owner:** `Turns` composes; `Design` and `Plans` supply their own facts.

**Files:** create `crates/core-db/migrations/0106_answered_at.sql` (`approved_at TEXT` on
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

### B-334 · A Claude Planner compacts at 200k

**Owner:** `Harness`; `shadows-agent` carries the setting.

**Files:** `crates/shadows-agent/src/{connection.rs,acp/session.rs}`, `crates/core-harness/src/setup.rs`.
Test: `crates/shadows-agent/src/acp_tests.rs`, `crates/shadows-core/tests/native_claude.rs`.

**Produces:** `SessionSetup.compact_window: Option<u32>`, sent as
`_meta.claudeCode.options.settings.autoCompactWindow` in the same `settings` object as `permissions`; and
`const PLANNER_COMPACT_WINDOW: u32 = 200_000` in `setup.rs`, set only for a `claude-code` Planner.

**Known (probe, 2026-12-23, Claude Code 2.1.357):** `/context` reports `/ 1m` without the setting, `/ 150k`
with 150000 and `/ 100k` with 100000, each with a 33k buffer. So 200k compacts near 167k. The probe
used `--settings`, not the adapter; the live check below covers the adapter.

- [ ] **Step 1: failing tests:** `settings_carry_the_window_beside_the_permissions` (both set, either
  alone, none → no `settings` key), and `only_a_claude_planner_gets_the_window` (Planner 200000;
  executor, designer, AYLUL and Codex `None`).
- [ ] **Step 2:** they fail. **Step 3:** implement. **Step 4:** they pass.
- [ ] **Step 5: live check.** `shadows serve`, a new Planner conversation, send `/context`: it reads
  `/ 200k`. Resume it after a daemon restart: the same. If the adapter does not pass it on, stop and
  report; do not fall back to an environment variable.
- [ ] **Step 6:** amend the planner-context spec and contracts; commit `feat(harness): compact the Planner at 200k`.

A Codex Planner keeps its own compaction: it was not measured.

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
`limitWords(limit, now): { text: string; blocked: boolean }`, used by F-208.

| `limit` | Text | Continue |
|---|---|---|
| `reported`, in the future | `Waiting for the limit to reset at 3:20 AM` | disabled, enabled by itself at that time |
| not `reported`, in the future | `Waiting for the limit to reset, probably at 3:20 AM` | enabled |
| in the past | `The limit has reset` | enabled |
| no time | `Waiting for the limit to reset (time unknown)` | enabled |

The time is local, with the day when it is not today. The badge says "Waiting for limit" in the
warning colours instead of "Failed". The operation event carries no `limit`, so a turn that ends as
`Failed` reads the operations again. Continue calls `wake`, with one command id kept until it is answered.

- [ ] Failing tests: the four rows; Continue enabled by itself with fake timers; a plain failure still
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

1. **Backend, one builder, in order:** B-330 → B-331 → B-332 → B-333, then B-334, B-335, B-336.
2. **Web, one builder, after the backend:** F-207 → F-208 → F-209.
3. One whole-branch review, then the full gate once before the PR.

B-334 is the smallest and saves the most. If this plan is split, it goes first, alone.

## Live checks before the PR

1. On a disposable project: propose five vision items (one call, five cards), approve them, send "go on":
   the Planner names what was approved without being told.
2. Approve one more card and press "Tell it now".
3. `/context` in the Planner's conversation reads `/ 200k`.
4. The plan page shows the Planner's turns and tokens.
5. The limit: it cannot be forced on a real account. Seed a cut turn and a cut attempt in a disposable
   database, then check the badge, the plan's line, Continue in both places, and a restart. The first
   real limit after the merge is checked and written in the stages file; until then it is listed there
   as not seen live.

## Done when

The Nabd Setup and Accounts brief is run again on the same models, and the Planner's cache-read tokens
are at least 40% lower, with the same corrections found. If they are not, the numbers go to Mohammed before
anything else is built.

## Not in this plan

- Resuming by itself when the limit resets.
- A limit for each account of one CLI.
- A list for `map_propose` and `roadmap_propose` after the first card.
- A compaction window for executors, designers or a Codex Planner.
