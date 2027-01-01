# Core backend stages

This file tracks the existing Shadows Core backend only. See
[the documentation map](../README.md) for AYLUL and independent service work.

## Now

Rules for every task: CLAUDE.md "Code structure"; its strict rule binds every task: start at
`AppCore`, work only in the owning service. Live keys: only `OPENROUTER` and `API_KEY_MINIMAX`,
read with a loop, never `. ./.env`, never printed or committed. Before dispatch the controller
expands each task's named scope into exact caller, test, contract and map paths and records the
affected test commands. A blocked task is not a builder assignment. Per-task checks are focused;
the full gate and whole-branch review run once before each delivery PR.

The local delivery program is complete: its slices 1, 1b, 3, 2, 4, 5 and 6 are on `main`, the last
at `449d4f95` (PR #70). Its plan is `docs/backend/plans/2026-11-09-local-delivery-program.md` at
`449d4f95`. The code record's slices 1 and 2 are on `main`: the contract check (PR #73, `7b7abec`), and
the project's state, its diagrams' data and `code_where` with the code record sent to the Planner
(PR #75, `4d69977d`). Codex commit recovery is on `main` in PR #75, and its live acceptance is closed
(`docs/backend/stages.md` at `4d69977d`, 2026-11-23). PR #76 (`e7b9332`) is on `main`: the project recheck on the plan page, the
streams that replace the polls, and the backend review fixes; its tasks are in the Shipped table.
The Claude Code catalog test passes signed in (Shipped, PR #76).
PR #77 (`3b17985f`) is on `main`: the Planner's project switches (§23.9 PR 3c), its tasks in the Shipped
table. PR #78 (`261c1abe`) is on `main`: delivery links between a plan, its tasks and their roadmap
outcome (§18.3), and named external connections with an editable project scope (B-236).
PR #79 (`6680cfd8`) is on `main`: the last five backend review fixes (B-244 to B-248); the suspended
name index and its `shadows-index` crate are gone; test temp files go under `target/tmp`. Its tasks are in the Shipped table.
PR #80 (`ec50f66f`) is on `main`: external agents work like the Planner (B-249 to B-261, B-263 to B-268), and the
guided MCP tools (B-269 to B-275). B-262, the external agents' live acceptance, is still open; see the
"External agents like the Planner" section below. Its tasks are in the Shipped table.
PR #81 (`4345a65d`) is on `main`: external approvals (B-276 to B-284). A decision names who proposed it; an
external agent approves its own vision, map and roadmap proposals and accepts its own decision after asking the
person; Core lists what waits for the person, and the person can decline it. B-281's live acceptance is done
(2026-12-06). Its tasks are in the Shipped table. B-262 and B-199 stay open. PR #82 (`2bdb2c81`) is on `main`: the Rasid run's improvements (B-285 to B-289). PR #83 (`ec9a1dbe`) is on `main`: native extensions (B1 to B13), project roles (B1 to B5, B3a), the project execution summary (B-291) and the designers' configuration (B-292). Their tasks are in the Shipped table; B-290 and B-293 to B-295 stay open. PR #85 (`1e566ff`) is on `main`: the backend packets of the performance plan (B-297 to B-303, B-309), versions and releases (B-304 to B-308), and a tool call's input and output read from the CLI's transcript (B-296). Their tasks are in the Shipped table; B-293 to B-295, B-199, B-262 and B-290 stay open. PR #86 (`a8b8610`) is on `main`: the Nabd live run's fixes (B-310 to B-315, and the small fixes S1, S2 and S4 of [the plan](plans/2026-12-21-live-run-fixes.md)). Their tasks are in the Shipped table; L1 to L4 of the plan stay open (Known and left). PR #87 (`e94efa9`) is on `main`: L2, everything waiting on the person in one place (B-316 to B-320, B-318a; F-195 to F-199). Its tasks are in the Shipped table; its live checks and the plan stay open (Known and left). PR #88 (`7c3ad7c6`) is on `main`: L4, a stopped or cut attempt's uncommitted files saved and put back (B-321 to B-326; F-200 and F-201 in `docs/frontend/stages.md`). Its tasks are in the Shipped table; L1, L3 and L5 of the plan stay open.

The Windows `testing7` run is recorded in `docs/evidence/2026-11-22-testing7-go-notes-live.md`
at `627a0e94`.

### B-343 · Usage by day and by assistant, with an estimated cost

- Status: done. Design approved by Mohammed on 2026-12-30. F-211 (`docs/frontend/stages.md`) shows it.
- Goal: `GET /api/aylul/usage` answers how much was used, when, and by which assistant.
- Where: `crates/core-usage` (owner), `crates/shadows-http/src/aylul_usage.rs`. No migration: every figure is in `aylul_usage` already.
- Request: `from`, `to` as today, and an optional `time_zone`, an IANA name, UTC when absent. An unknown name is refused as an invalid period is. `jiff` is in the workspace already.
- Answer, in place of `by_provider` and `by_model`, which only the page of F-211 reads:
  - `totals`.
  - `days`: `{date, totals}` for every local day the period touches, in order, empty ones too. A day follows the zone's own midnights, also across a clock change.
  - `agents`: `{agent_slug, totals, models: [{model, provider_slug, provider_name, label, totals}]}`, most tokens first, ties by key. A provider's name and label come from its latest row, as today.
  - Every `totals`: `turns`, `turns_without_tokens` (all counters zero or missing), `tokens_in` (neither read from nor written to the cache), `cache_read`, `cache_write`, `tokens_out`, and `cost`.
  - `cost`: null when no turn in the group has a price, else `{amount, currency, estimated, unpriced_turns}`. `estimated` is true once one amount in it is ours. A turn without tokens costs nothing and is not unpriced.
- Pricing: a cost the provider reported and `trusted_cost` accepts wins. Otherwise a turn of the `anthropic` preset whose model is in the price list is estimated from its four counters. Any other turn is unpriced; never guess a price from a similar name. Strip only the `[1m]` mark before looking a model up.
- The price list is one small table in `core-usage`, with the date it was read (2026-12-30) and its source, https://platform.claude.com/docs/en/about-claude/pricing. USD for a million tokens, as input / 5-minute cache write / cache read / output:
  - `claude-fable-5-2` 8 / 10 / 0.20 / 40; `claude-fable-5-1` 10 / 12.50 / 0.25 / 50; `claude-fable-5` 10 / 12.50 / 1 / 50
  - `claude-opus-5-6` and `claude-opus-5-5` 4 / 5 / 0.20 / 20; `claude-opus-5`, `claude-opus-4-8`, `claude-opus-4-7`, `claude-opus-4-6` 5 / 6.25 / 0.50 / 25
  - `claude-sonnet-5-6` and `claude-sonnet-5-5` 2 / 2.50 / 0.10 / 10; `claude-sonnet-5` 2 / 2.50 / 0.20 / 10; `claude-sonnet-4-6` 3 / 3.75 / 0.30 / 15
  - `claude-haiku-4-5` 1 / 1.25 / 0.10 / 5; `claude-haiku-5-5` 0.10 / 0.125 / 0.01 / 0.50, only when all of the turn's input is at most 100,000 tokens. Over that its price depends on each request, which a turn's row does not hold, so the turn is unpriced.
- Our engine writes the 5-minute cache (`crates/shadows-assistant/src/model.rs`), so that is the write price.
- Tests: the approved example (one `claude-opus-5-6` group of 42 in, 178,547 read, 70,242 written and 2,775 out is about 0.4425 USD, estimated); a reported cost beside an estimated one; an unknown model; a turn without tokens; a turn just before and just after local midnight; empty days. Change the tests of `crates/shadows-core/tests/aylul_usage.rs` that assert the old shape.
- The answer breaks its old shape: raise the API protocol to 5 (`crates/shadows-http/src/version.rs`) with its test, and update `api/openapi.json`. Leave `web/` alone: F-211 regenerates its client.
- Update `crates/core-usage/contract.yaml` where its cost rule changes.

### B-344 to B-346 · What the review of PR #93 left

Three separate faults in `crates/core-runs`, found by reading PR #93 after its merge and approved by
Mohammed on 2026-12-30. One builder takes them in this order, one commit each. No route, served type
or migration changes. For each: `cargo test -p core-runs`,
`cargo test -p shadows-core --test all runs_attempts::branches`, `cargo fmt --all --check`, and
`cargo clippy -p core-runs -p shadows-core --all-targets -- -D warnings`.

#### B-344 · An automatic merge stops at every sensitive file, however it is named

- Status: done
- Start at: `crates/core-runs/src/risk.rs`, `sensitive`. Only `check_automatic` calls it, so a person's own merge is never refused by it. Keep it so.
- Fault: the path is made lower case before it is split, so `AuthController.php` is the one word `authcontroller` and passes. Dependency files of Python, Ruby, Gradle, Maven, Docker and Bun pass too.
- Words: split the path **as it is written** at every character that is not a letter, and inside a run of letters before a capital that follows a small letter, and before the last capital of a run of capitals that a small letter follows (`APIAuth` is `API`, `Auth`; `OAuth2Service` is `O`, `Auth`, `Service`). Then compare whole words in lower case. A digit parts words. Use a plain function over `char`s; no `regex` dependency.
- The words: those of today, and `authenticate`, `authorize`, `oauth`, `permission`, `secret`, `credential`, `credentials`, `password`, `passwords`, `deployment`. Not `token` (design tokens, tokenizers) and not `login`.
- Files and folders, by a path part in lower case. Those of today, and:
  - JavaScript: `npm-shrinkwrap.json`, `pnpm-workspace.yaml`, `bun.lock`, `bun.lockb`, `deno.json`, `deno.lock`, `.npmrc`
  - Rust: `.cargo`, `rust-toolchain`, `rust-toolchain.toml`
  - Python: `pyproject.toml`, `uv.lock`, `poetry.lock`, `pdm.lock`, `pipfile`, `pipfile.lock`, `setup.py`, `setup.cfg`, and a name that starts with `requirements` and ends with `.txt`
  - Ruby: `gemfile`, `gemfile.lock`
  - JVM: `pom.xml`, `build.gradle`, `build.gradle.kts`, `settings.gradle`, `settings.gradle.kts`, `gradle.properties`, `gradle.lockfile`, `libs.versions.toml`, `gradle-wrapper.properties`
  - .NET and Apple: a name that ends with `.csproj`, `packages.lock.json`, `nuget.config`, `podfile`, `podfile.lock`, `package.swift`, `package.resolved`
  - Containers and CI: `dockerfile`, a name that starts with `dockerfile.` or ends with `.dockerfile`, a name that starts with `compose.` or `docker-compose` and ends with `.yml` or `.yaml`, `.gitlab-ci.yml`
- Test: more cases in `distinguishes_review_paths_from_ordinary_edits`. Stopped: `app/Http/Controllers/AuthController.php`, `src/PaymentService.ts`, `src/APIAuth.kt`, `src/OAuth2Service.java`, `lib/userPermissions.dart`, `backend/requirements-dev.txt`, `Dockerfile`, `docker-compose.prod.yml`, `Gemfile.lock`. Let through: `src/author.rs`, `src/AuthorCard.tsx`, `src/authoring/Page.tsx`, `src/tokens.css`, `docs/requirements.md`. Test cases by behaviour, not one for each name in the list.
- Known and accepted: a name in small letters without a separator (`authcontroller.php`) still passes.
- Done when the cases pass and `auto_merge_requires_evidence_and_respects_review_paths` still does.

#### B-345 · A finished plan's folder goes when only rebuilt files are left in it

- Status: done
- Start at: `crates/core-runs/src/git.rs`, `build_file`, read by `remove_worktree`.
- Fault, in two halves. Only `target` and `node_modules` count as rebuilt, so `dist/` or `test-results/` keeps the folder for ever: the folder of a `models_proxy` plan was kept by 239 such files. And the names a person's own file may have (`.env*`, `credentials`, `*.pem`, `*.db`, …) are looked for inside packages too, where they are the package's own.
- The function sees only files Git ignores; a file Git does not know, or a change, still keeps the folder through `untouched()`. Compare names in lower case, in this order:
  1. A path that is not UTF-8: keep the folder, as today.
  2. A folder above the file is one of these: rebuilt, whatever the file is called. `node_modules`, `target`, `vendor`, `.venv`, `venv`, `__pycache__`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`, `.gradle`, `.dart_tool`, `.turbo`, `.parcel-cache`, `.pnpm-store`.
  3. The file is one of these, anywhere: rebuilt. `.ds_store`, `thumbs.db`, `desktop.ini`, `.eslintcache`, `.stylelintcache`, `.phpunit.result.cache`, `.coverage`, and names that end with `.pyc` or `.tsbuildinfo`.
  4. A folder above it is one of these: rebuilt, unless a part of the path has a personal name (the list of today, unchanged) or the path ends with `/`, which is a repository of its own. `dist`, `build`, `.next`, `.nuxt`, `.svelte-kit`, `coverage`, `test-results`, `playwright-report`, `.vite`, `.cache`.
  5. Anything else: keep the folder.
- Not in the lists, on purpose: `bin`, `obj`, `out`, `tmp`, `logs`, `storage`, `data`. People keep files of their own there.
- Correct the comment above the function: it says what this rule now is, in two or three lines.
- Checked on this machine on 2026-12-30 with these exact lists: `models_proxy` (31,201 ignored files) would be kept by none, down from 239; another real project (20,640) only by its `.env`.
- Tests: a table in a new `mod tests` of `git.rs`. Rebuilt: `target/debug/x`, `web/node_modules/sdk/lib/credentials/a.js`, `node_modules/p/.env.example`, `.venv/lib/cacert.pem`, `frontend/dist/app.js`, `a/__pycache__/m.pyc`, `web/tsconfig.tsbuildinfo`. Kept: `.env`, `web/.env.local`, `data/app.sqlite3`, `dist/.env`, `build/server.key`, `build/other/`, `dist`, `notes/todo.txt`. In `crates/shadows-core/tests/runs_attempts/branches.rs`, add `frontend/dist` to the folders of `uncommitted_work_sends_the_plan_to_a_folder_of_its_own_and_stays` (and to its exclude file), and leave `hidden_untracked_files_force_isolation_and_ignored_evidence_survives_merge` as it is: its `.env` must still keep the folder.
- Done when both pass.

#### B-346 · A plan's folder somebody removed is forgotten, not reported as kept

- Status: done
- Start at: `crates/core-runs/src/finish.rs`, `end_place`, the arm `Some(top) if !Path::new(top).exists()`.
- Fault: since PR #93 it answers `Err("Missing worktree")`. The page then says that files are kept in a folder that does not exist, Git keeps a stale worktree entry, and a branch merged on GitHub is not removed, because `kept` is set.
- Fix: that arm is `own.prune_worktrees().await` again, as it was before. A prune that fails is reported as every other failure there is. Keep the rest of PR #93's change: the merged branch goes only when nothing was kept and its commits are held by `refs/shadows/merged/<id>`.
- Test, in `branches.rs`: **close** the branch, do not merge it. A local merge calls `on_branch` first, which makes a missing folder again, so a test with `Merge` passes with the fault in place. Take task 3 to `Review` with a folder of its own (as `uncommitted_work_…` does: a draft in the project's folder), remove that folder with `std::fs::remove_dir_all`, then `act(3, BranchAct::Close)`. Expect `BranchState::Closed`, `kept_folder` of `None`, no line of `git worktree list --porcelain` with that folder, and the branch still there: closing never deletes it. See it fail before the fix.
- Done when that test passes.

### B-347 · What Claude says between two steps reaches the conversation

- Status: done. Found and approved by Mohammed on 2026-12-31.
- Fault: he asked a working designer what it was doing. Claude answered seven seconds later, and Shadows showed and kept nothing. The models of today send some of their words between two tool calls as a thought (`agent_thought_chunk`), and `Mapping::forward` in `crates/shadows-agent/src/acp/mapping.rs` drops that kind in its last arm.
- Checked on 2026-12-31 through our own adapter, on the account: Opus 5.6 and Sonnet 5.6 send whole sentences meant for the person this way, with a `message_id`, in deltas, ended by an empty line. Haiku 5.5, Haiku 4.5 and Opus 4.6 sent none. Reasoning itself comes empty, and the adapter sends no chunk for it. Another company's model on Claude Code (MiniMax) sends its **whole reasoning** as thoughts: that must never be shown.
- Build:
  1. `crates/shadows-agent/src/events.rs`: a new `HarnessEvent::Note { message_id: Option<String>, text: String }`, next to `Chunk`. Its comment says what it is: words the harness sent as a thought, which are the agent's to the person only on Claude's own models.
  2. `mapping.rs`: `SessionUpdate::AgentThoughtChunk` with text becomes `Note`, as `AgentMessageChunk` becomes `Chunk`. Other content is dropped.
  3. `crates/core-harness/src/route.rs`, beside `without_auto_notice` and in its shape: `notes_as_words(claude: bool, next)`. A `Note` becomes a `Chunk` with the same id and text when `claude` is true, and is dropped when it is not. Every other event passes. So nothing past the session ever sees a `Note`.
  4. `crates/core-harness/src/live.rs`, where `without_auto_notice` is put on: `claude` is `context.harness == policy::CLAUDE_CODE && aylul_usage.is_none()`, a Claude Code session on the account its CLI is signed in to. Work it out there, before `aylul_usage` moves into `OpenSession`.
  5. Matches that must be whole (`Collector::push` in `crates/core-turns/src/entries.rs`) list `Note` with the events that write nothing.
- So a note is an ordinary message of the agent: it streams, is kept in its place between the tools, and is there after a reload. No new entry kind, route, served type, migration or web change.
- Not in this task: a provider's session, even one that runs a Claude model; Codex; AYLUL's own engine; words lost before this change.
- Tests:
  - `crates/shadows-agent/src/acp_tests.rs`, with its `mapped` helper: a thought chunk with text and a `messageId` gives a `Note` with both.
  - `route.rs`, in a `mod tests`: on the account a `Note` comes out as a `Chunk` with its id; on a provider nothing comes out, and a `Chunk` passes in both.
  - `crates/core-turns/tests/entries.rs`: words, a tool, words of another message, a tool: two messages, each before its tool. Only when no test there says it already.
  - No `fake-acp` scenario: the live look is done by hand after the build.
- Run: `cargo test -p shadows-agent`, `cargo test -p core-harness`, `cargo test -p core-turns`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --features fake-acp/test-support -- -D warnings`.
- Correct `crates/shadows-agent/contract.yaml` or `crates/core-harness/contract.yaml` only where a line there becomes wrong.
- Done when these pass.

### B-349 to B-353 · The knowledge reaches the executor

Step 1 of [one living plan](plans/2027-01-01-one-living-plan.md#step-1-the-knowledge-reaches-the-executor),
approved by Mohammed on 2027-01-01, where each part is described. Built on `claude/rasid-findings`, in this
order. Steps 2 and 3 wait until it is tried and measured on Rasid.

| Task | Part of step 1 | Status |
|---|---|---|
| B-349 | 3 · The text that matches the code wins | built |
| B-350 | 2 · A changed function without a text is noticed | built |
| B-351 | 1 · The brief carries the logic of the functions a task touches | built |
| B-352 | 4 · `code_where` on one function gives its code, uses and history | built |
| B-353 | 5 · A check runs again only when its files changed | built |

### B-348 · What a designer is told is true, short and useful

- Status: done. Found by a designer in the rasid project, checked and approved by Mohammed on 2026-12-31. For the backend fixer.
- Four faults, each its own fix. Nothing here changes a route, a served type, a table or the web.

**1. "No identity yet: propose directions", while an accepted decision fixes the style**

- Cause: `StageRules::designer_line` in `crates/core-design/src/stage.rs` looks only at the identity. In rasid, decision D7 (accepted) already fixed the colours and the font, and the designer was asked to propose others.
- Fix: when there is no identity and there are accepted decisions, the line says: `No identity yet. Accepted decisions: D1 <title>; D7 <title>. If one of them fixes the style, read it with decision_list and record it with identity_put; if none does, propose directions with identity_put, one version each, and the person picks one.` With no accepted decision the line stays as it is today. The code does not guess which decision is about style.
- `Decisions` in `analysis.rs` keeps the id and title of each accepted decision (the latest accepted version of an id) in place of the bare id, and `Analysis` carries them in a field that is not served (`#[serde(skip)]`). At most the 20 latest are named.

**2. The opening message carries finished tasks in full, each several times**

- Cause: `screens_brief` in `crates/core-turns/src/design_brief.rs` writes title, goal and acceptance of every bound task under every Screen. A task finished in version 2 of a plan is bound in version 1 too, so it comes twice. In rasid 27,000 of 29,000 characters were tasks, 7,500 of them distinct, and all of them were finished.
- Fix, in `screens_brief` only; `Evidence::matches` stays, because saved mockups keep its evidence:
  - A finished task (`TaskEvidence.completed`) is `{"title", "done": true}`, without goal and acceptance.
  - Under one Screen, two tasks that come out equal are written once.
  - An unfinished task is written in full under the first Screen that has it. Under a later Screen it is `{"title", "same_as": "<id of that first Screen>"}`.
- The tool that calls `mockup_targets_for` gives the same list. If its description says what a task holds, correct it.

**3. "7 screens (0 approved)" after the person approved five designs**

- Cause: `Analysis::summary` counts approvals of the Screen's description. An approved mockup is counted nowhere in that line.
- Fix: the part for screens reads `7 screens (0 descriptions approved, 5 designs approved)`. The number of designs is the live Screens that are in `drawn`, which `analysis_in` already loads. Keep it in a field that is not served. The other areas keep their wording, and `AreaReadiness.approved` keeps its meaning.

**4. Warnings about files the preview never loads**

- Cause: `Bundle::check` in `crates/core-design/src/mockup_bundle.rs` runs `check_page` and `check_css` on `source/` too. Those files are for the builders to read, and the preview never loads them, so `@import "tailwindcss"` there warns on every save.
- Fix: that loop skips paths that start with `source/`. The size and image checks before it still cover them.

- Tests, each seen failing first:
  - `crates/core-design/tests/mockup_preview.rs`: a page with a `source/index.css` that imports `tailwindcss` gives no warning, and the same import in `css/main.css` still does.
  - `core-design`, in a `mod tests` beside the code: the designer's line with an accepted decision and no identity names it; without one it keeps today's words; an approved design is counted in the screens part.
  - `crates/core-turns/src/design_brief.rs`: move the choice of what is written for a task into a small pure function and test it there: a finished task twice gives one short entry, and an unfinished task under two Screens is full once.
  - No test compares a whole prompt text, and there is no `fake-acp` scenario.
- Run: `cargo test -p core-design`, `cargo test -p core-turns`, `cargo test -p shadows --test all design_sessions::`, the same for `design_routes::` and `openapi::`, `cargo fmt --all --check`, and `cargo clippy --workspace --all-targets --features fake-acp/test-support -- -D warnings`. `api/openapi.json` must not change.
- Correct a contract or spec line only where it becomes wrong.
- Done when these pass.

### B-330 through B-337 · Wake the Planner less, and continue after a usage limit (L1)

[Approved plan](plans/2026-12-23-l1-wake-the-planner-less.md) (Mohammed, 2026-12-23). Each task's section there is its
full text: the change, the interfaces, the tests by name and the documents. Build them in the order below, one
commit each. A section's **Files** are the task's Touch list.

**What to read.** Of this file, this block and your own task. Of the plan, "What the code does today", "Decisions this
plan makes", "Global constraints" and your task's section, then `BegunBy` and the account's wait in B-330 when you
build B-331 or B-333. Of the code, what your task's `Read:` names: find a symbol with the LSP and Read its lines
alone; a contract key with `grep -n '<key>:'`, then those lines. The five contracts are 68 to 116 KB each: never
read one in full.

Every task may also touch, beside its own Files: the `contract.yaml` of each crate it changes and of
`crates/core-db`, `crates/shadows-http` and `crates/shadows-mcp`; the specs its last step names; `docs/codebase/README.md`;
this file; `api/openapi.json` with `crates/shadows-http/src/openapi.rs` when a served type changes;
`crates/core-db/tests/fixtures/base_migrations.sha384` with `crates/core-db/tests/migration_checksums.rs` for a
migration; any test that asserts the behaviour the task changes or lists every table, route or tool. And the lines that connect its own change, no other behaviour: a crate's `lib.rs` (modules, re-exports), its
`Cargo.toml` with `Cargo.lock` for a crate already in the workspace, `crates/shadows-http/src/routes/core.rs` and
`deadline.rs`, `crates/core-turns/src/record.rs`, `crates/shadows-core/src/{lib.rs,error.rs}`, a crate's `error.rs`,
`crates/shadows-http/src/failure/`, `crates/shadows-mcp/src/refusal.rs`, and `testing` modules. The report names any
other file it changed and why.

No new `fake-acp` or `fake-codex` scenario. The tests follow "Tests" in `CLAUDE.md`: a test the plan names that
would only repeat another, or match a text, is left out.

Every task's checks: what its Step 4 names; `cargo test -p core-db` when it adds a migration; `cargo test -p
shadows --test all openapi::`; and "Working on a task" in `docs/backend/AGENTS.md`. A live check that needs the person's account is left to the controller: report it as
not run. `web/src/api/schema.d.ts` and the web's deadlines copy are regenerated by F-207, not here.

#### B-337 · Limits belong to an account
- Status: done
- Plan: section B-337
- Read: `Sessions::open_with_images`, `open_live`, `lease_events`; `store/limits.rs` whole; `Harness::list`, `limits_of`;
  `accept` in `core-turns/src/turn.rs`; `require_account` in `codex/session.rs`; `environment` and `process_spec_with` in
  `claude.rs`; `harness_version` in `shadows-core/src/app.rs`, for a bounded `shadows-process` run
- Done when: the section's tests pass

#### B-330 · A turn cut by a usage limit says so
- Status: doing
- Plan: section B-330
- Read: `turn.rs` from `accept` to `watch_turn`'s end; `AcpError::from_rpc`; `dispatch` in `codex/prompt.rs`; `failed_in`,
  `completed_in` in `core-operations/src/store/lifecycle.rs`; `store/operation.rs` whole; `start_turn`;
  `record_invocation_in`; the callers of `send_with_default_effort`
- Needs: B-337
- Done when: the section's tests pass

#### B-331 · While an account waits, Shadows starts nothing on it
- Status: todo
- Plan: section B-331
- Read: `queue.rs` whole; `watch.rs` whole; `settle_ended`; `store/recover.rs` whole; `notify.rs`: `ended_notice`,
  `notify_ended`; `checks.rs` around `returns_since`; `message.rs`: `pump_messages`, `send_agent_message`;
  `planner.rs`: `start_for`; `amend.rs` whole; `saved.rs`: what `recover_scope` calls
- Needs: B-330
- Done when: the section's tests pass, and the whole `cargo test -p shadows-core --test runs_attempts`

#### B-332 · The next turn says what the person answered
- Status: todo
- Plan: section B-332
- Read: `spawn.rs`: `start`; `prompt.rs` whole; `waiting.rs` whole; `store/proposal_approval.rs`, `store/map_approval.rs`
  and `store/roadmap_approval.rs`: the update that approves; `approve_plan_with` in `core-plans/src/store/edit.rs`;
  `heard_design_references_in`, the same idea for mockups
- Needs: B-330
- Done when: the section's tests pass

#### B-333 · Waiting notices share one turn, and the person can wake the Planner
- Status: todo
- Plan: section B-333
- Read: `queue.rs`, `store/queue.rs` and `store/turn.rs` whole; `send_inner`, `start_command`, `in_name_of`; `start_session`
  in `codex/session.rs` and the reply match in `codex/connection.rs`; the `SessionNotFound` arm in `live.rs`;
  `crates/shadows-http/src/queue.rs`; `POST …/queue` in `deadline.rs`
- Needs: B-331, B-332
- Done when: the section's tests pass

#### B-334 · The person chooses when a Claude Planner compacts
- Status: todo
- Plan: section B-334
- Read: `SessionSetup` and its `meta`; `setup.rs`: the Planner's, the designer's and the executor's setup;
  `store/preferences.rs` whole; B-337's reopening check; `Turns::send` and `queue`; the effort route in
  `crates/shadows-http/src/harness.rs`
- Needs: B-337
- Done when: the section's tests pass

#### B-335 · `vision_propose` takes a list
- Status: todo
- Plan: section B-335
- Read: `store/proposals.rs` and `store/proposal_origin.rs` whole; `propose_vision`; `VisionProposeArgs` and
  `vision_propose` in `workspace_tools.rs`; the vision steps in `project-state/src/next.rs`
- Done when: the section's tests pass

#### B-336 · A plan's usage includes its Planner
- Status: todo
- Plan: section B-336
- Read: `usage.rs` and `transcript.rs` in `core-runs` whole; `spent` in `shadows-agent/src/transcript.rs`, and
  `transcript/tool_call.rs`; `runs_attempts/usage.rs` whole
- Done when: the section's tests pass

After the web's part, the controller runs the plan's "Live checks before the PR". L1's 40% target stays open until a
run shows it ("Done when" in the plan).

### B-293 through B-295 · Linked designers, revisions and attempt pins

- [Tasks 2–4](plans/2026-12-10-ui-ux-mockups.md) implemented in `8f1a57f0`, `4b579287`, `fed51823`.
- Pending live acceptance with both crossed provider pairs, including designer instructions, skills, MCP and resume.

### Shipped

A shipped task's entry, and its plan once deleted, are in this file in Git at the commit named.

| PR | Work | Tasks | Entries at |
|---|---|---|---|
| #41 | Architecture restructuring (plan at `c604d06c`) | A-0 to A-21, A-23, B-10, B-11; A-8c, A-8d, A-19b, A-19c in `d7a722cd` | `c7e7bac4` |
| — | A-6 settled with no code change (approval-authority spec §24.2, 2026-10-27) | A-6 | `4d5c022d` |
| #45 | The breakdown route goes; fixtures close their database first | A-7b, B-12 | `29ddfd88` |
| — | A-22 (product workspaces) deferred, trigger in [future](../core/future.md) "Housekeeping" | A-22 | `3dc2437f` |
| #46 | `PATCH /api/me` | B-13 | `e95b79c3` |
| #47 | The Hermes daemon goes; AYLUL project check and master key move into Core | A-8b1, A-8b2, B-14 to B-18 | `4f23c717` |
| #48 | Tool activity ([spec](specs/2026-10-31-tool-activity-design.md)) | B-19 to B-23 | `ce31036d` |
| #49 | AYLUL agents and panel, Core side | B-24 to B-34 | `b40e077b` |
| #51 | Agent identity and background tasks | B-35 to B-37 | `16da6b8c` |
| #52, #53 | Per-tool MCP permissions, and its review fixes | B-38, B-39, F-80 | `9c7c7e5a` |
| #54 | Agent groups, messaging slice 1 ([spec](specs/2026-11-03-agent-messaging-design.md)) | B-40 to B-46, F-81 to F-85, U-9, U-10 | `9e5b9ab2` |
| #55 to #57 | Planner context slices 1 to 3 ([spec](specs/2026-11-04-planner-context-design.md)) | B-47 to B-59, F-86 to F-89 | `fc78cb7`, `024432fc`, `1b413fc4` |
| #58 to #61 | Structure and depth, slices 1 to 5 | B-60 to B-82, F-90 to F-95 | `26bf739e`, `b64242a7`, `a4f89386` |
| #62 | ACP upgrade and conversation order | B-83, B-84, F-96 | `3a443ea0` |
| #63 | Codex app-server | B-85 to B-87, F-97 | `217d7540` |
| #64 | Executors, slices 0 and 1 | B-89 to B-93, F-98 | `c71b263d` |
| #65, #66 | Local delivery slices 1, 1b and 3, and its review fixes | B-95, B-96, B-99 to B-101, B-103, B-104, B-106, B-120 to B-136, F-106 to F-113 | `617d806f` |
| #67 | Codex images and language servers, slice 2 ([design](specs/2026-11-13-language-servers-design.md)) | B-137, B-138a, B-138 to B-146, F-114 to F-116 | `db760593` |
| #68 | Slice 4: attempt context, task questions, conflicts and compatible ready groups ([design](specs/2026-11-14-task-questions-design.md)) | B-107 to B-109, B-147, B-148, F-102; B-149 (acceptance: browser on `testing4`, 2026-11-14; closed 2026-11-18; its live tests ran in #72, B-164) | `d73bb646` |
| — | Codex in the real Planner and executors slice 1, accepted by Mohammed in the browser (2026-11-15); their plans deleted | B-88, B-94 | `7846c2d9` |
| #69 | Slice 5: checks, returns and messages to a task's agent ([design §5.3, §5.4](specs/2026-11-08-executors-design.md#54-checks-shadows-runs-mohammed-2026-11-15)) | B-111, B-113, B-114, B-150, B-151 (acceptance, evidence (`docs/evidence/2026-11-15-slice-5-checks.md` at `4031168f`)) | `4031168f` |
| #70 | Slice 6: stop control, interruption, project rechecks and decisions (plan `docs/backend/plans/2026-11-16-slice-6-stop-control.md` at `449d4f95`; accepted in the browser on `testing6`, 2026-11-16) | B-117, B-152, B-153, B-154, B-105, B-118; F-121 to F-124 | `449d4f95` |
| #71 | Executor choices per task, the Codex protocol check (plan `docs/backend/plans/2026-11-18-codex-protocol-check.md` at `0e281585`), global external connections (plan `docs/backend/plans/2026-11-18-external-agent-connections.md` at `0e281585`; [spec](specs/2026-11-18-external-agent-connections-design.md)); executor choices plan at `0e281585`, shared request `docs/shared/requests/2026-11-18-executor-choices.md` at `0e281585` | B-155 to B-158, B-160, B-161; F-125 | `0e281585` |
| #72 | Plan progress for a plan version (B-163, F-127), one delivery's start failure refused without stalling the others (B-162), slice 4's live tests and the planned-consumer fix (B-164, B-166; evidence `docs/evidence/2026-11-18-slice-4-live.md`), structure and depth on a real provider (B-165; evidence `docs/evidence/2026-11-18-structure-and-depth-live.md`), Settings › Code as one row (F-126), visual acceptances (F-128; evidence `docs/evidence/2026-11-18-visual-acceptance.md`) | B-162 to B-166; F-126 to F-128 | `753b26a4` |
| #73 | Task contracts checked against the code: file refusals (B-167, B-169), a big listing no longer stalls Shadows (B-168), the code record's first slice (plan `docs/backend/plans/2026-11-19-code-record.md` at `7b7abec`; the `contract` check and the record written with done, B-170 to B-173; acceptance on Sonnet with pyright, B-174; evidence `docs/evidence/2026-11-19-code-record-live.md`), the Report tab's contract row (F-129) | B-167 to B-174; F-129 | `7b7abec` |
| — | Executor choices accepted by Mohammed in the browser (2026-11-18); the signed-in live tests were not recorded. Its plan is deleted (`docs/backend/plans/2026-11-18-executor-choices.md` at `7029198`) | B-159 | `7029198` |
| #75 | Project state and the code record: Design's tables and screens pinned by tasks, element states, `project_state` (B-175 to B-181, B-187; evidence `docs/evidence/2026-11-21-code-record-2-live.md` at `4d69977d`); `code_where` and the Planner asking it, and the code record sent with the Planner's context (B-182 to B-186, B-188 to B-193); Codex commit recovery: the Git-write procedure and Start's readiness for an attempted task (plan `docs/backend/plans/2026-11-22-codex-commit-recovery.md` at `4d69977d`; B-194, B-195; B-196 closed 2026-11-23; evidence `docs/evidence/2026-11-22-codex-commit-recovery-live.md` at `4d69977d`); the web's state, diagrams and `code_where` (F-130 to F-136) | B-175 to B-195; F-130 to F-136 | `4d69977d` |
| #76 | The plan page's project recheck and its live panel (B-206, B-207); the project and thread streams replace the polls (B-208 to B-210); a hold reports only project files (B-197); the Codex 0.171.0 protocol (B-198); a Codex conversation in `ask` commits (B-201); an interrupted recheck runs again (B-202); a slow Codex start names its reason (B-203); Shadows' Codex model list reread (B-204); the Claude Code catalog test passes, no code change (B-205); the backend review fixes (B-211 to B-229; plan `docs/backend/plans/2026-11-25-backend-review-fixes.md` at `e7b9332`; its deferred tasks shipped in #79, `6680cfd8`) | B-197, B-198, B-200 to B-229; F-137 to F-144 | `e7b9332` |
| #77 | The Planner's project switches (§23.9 PR 3c; plan `docs/backend/plans/2026-11-25-planner-project-switches.md` at `3b17985f`; accepted on Claude Code through `shadows serve` and the browser on 2026-11-25, `docs/evidence/2026-11-25-planner-switches-probe.md` at `3b17985f`) | B-230 to B-235; F-145 to F-148 | `3b17985f` |
| #78 | Named external connections with an editable project scope (plan `docs/backend/plans/2026-11-26-external-connection-management.md` at `261c1abe`); delivery links between a plan, its tasks and its roadmap outcome (§18.3; plan `docs/backend/plans/2026-11-26-delivery-traceability.md` at `261c1abe`; live run `docs/evidence/2026-11-26-delivery-traceability-live.md`) | B-236 to B-243; F-149 to F-152 | `261c1abe` |
| #79 | The last five backend review fixes: a call-hierarchy question bounded by one deadline and a root cap (B-244); the map's parents indexed once during validation (B-245); usage rows folded as SQLite returns them (B-246); one table for the crate dependency rules (B-247); the suspended name index and the `shadows-index` crate removed, migration `0082` drops `code_tag` (B-248). Also: test temp files under `target/tmp`; `fake-acp` and `fake-codex` built once per nextest run; `.claude/settings.json` enables the Rust and TypeScript language-server plugins | B-244 to B-248 | `6680cfd8` |
| #80 | External agents like the Planner: a project grant on the Planner's task calls (B-249); vision, map and roadmap proposals, decisions and design elements kept with their provenance (B-250, B-251); an executor chosen by an external agent (B-252); the external inventory grown to the Planner's (B-253); each attempt's report kept for its author, one wait over MCP and HTTP, and a task run that says its result waits (B-257 to B-261); the review findings and every notice to its author (B-263 to B-268); guided MCP tools: every shape finding reported, `project_state` answers the stage's next steps, `draft_start` takes `command_id` and links outcomes, `draft_prepare` removed (B-269 to B-274); the `testing10` acceptance with no guessed refusal (B-275; evidence `docs/evidence/2026-11-29-guided-mcp-tools-live.md`). Late CI fixes: the desktop job creates `target/tmp` before cargo, migration `0084`'s checksum is pinned, six stale tests are updated. B-262 stays open | B-249 to B-261, B-263 to B-275 (B-262 open); F-153 to F-157 | `ec50f66f` |
| #81 | External approvals: a decision names who proposed it and every proposal keeps its connection (B-276); an external agent approves its own vision, map and roadmap proposals (B-277) and accepts its own decision (B-278) after asking the person (B-279); route registration split by domain (B-280); what waits for the person, listed by Core (B-282); the person declines a pending proposal and the decline is served over HTTP (B-283, B-284); the live acceptance with Claude Code and the browser (B-281; evidence `docs/evidence/2026-12-06-external-approvals-live.md`; plan `docs/backend/plans/2026-12-05-external-approvals.md` at `4345a65d`). The web's "Waiting for you" queue (F-158 to F-164; plan `docs/frontend/plans/2026-12-05-waiting-for-you.md` at `4345a65d`) | B-276 to B-284; F-158 to F-164 | `4345a65d` |
| #82 | The Rasid run's improvements: a confirmation shows what it waits for, the agent is told how to wait, a large plan is read in summary and patched by field, paths stay in the project and missing reads warn, and each attempt's spend is read from the CLI's transcript (plan `docs/backend/plans/2026-12-07-improvements.md` for B-290) | B-285 to B-289 | `2bdb2c81` |
| #83 | Native extensions: marketplace browsing, native changes, access per project role and provider, the managed Codex home, the provider matrix and plugin grants (plan `docs/backend/plans/2026-12-13-native-extensions.md` at `ec9a1dbe`; [spec](specs/2026-12-13-native-extensions.md)); project roles and standalone designers (plan `docs/backend/plans/2026-12-12-project-agent-roles.md` at `ec9a1dbe`); the project execution summary (plan `docs/backend/plans/2026-12-10-project-executions.md` at `ec9a1dbe`); the designers' configuration (plan `docs/backend/plans/2026-12-10-ui-ux-mockups.md`, Task 1) | Native B1 to B13; roles B1 to B5 and B3a; B-291; B-292 | `ec9a1dbe` |
| #85 | Performance, the backend packets: the baseline (B-297), the executor check before adapter work (B-298), request deadlines and their enforcement (B-299, B-300), multiplexed subscription sets and the multiplexed SSE (B-301, B-302, B-309), bounded ordinal reads (B-303); versions and releases: the release-please trial, the desktop rename to Shadows, release tooling versions, protocol versions announced and checked, and the record of what waits (B-304 to B-308); a tool call's input and output read from the CLI's transcript (B-296). Plans: `docs/frontend/plans/2026-12-16-performance.md`, `docs/frontend/plans/2026-12-18-one-stream-per-browser.md`, `docs/backend/plans/2026-12-16-versions-and-releases.md`, each at `1e566ff`; performance evidence `docs/evidence/2026-12-16-performance-results.md` | B-296 to B-309 (B-297 to B-303, B-304 to B-308, B-309) | `1e566ff` |
| #86 | The Nabd live run's fixes: a failed language server stops after three starts and names its command (S1); install lines for macOS and Linux (S2); the Planner's change notes ignore writes that changed nothing (B-310); done marks carry over to a new plan version for unchanged tasks (B-311); a Planner card is declined (B-312, F-193); the designer receives the project's decisions and approved mockups (B-313); an external agent links its plan to a roadmap outcome (B-314, F-194); a recheck runs each check command once (B-315). Plan `docs/backend/plans/2026-12-21-live-run-fixes.md` stays for L1 to L4; the full text of its §1 and §2 is in Git at `6830196` | B-310 to B-315; S1, S2 (small fixes); F-193, F-194 (web) | `a8b8610` |
| #87 | L2, everything waiting on the person in one place: the Planner's pending cards and decisions listed with their entry ordinal (B-316); a first map stays valid when the approved vision change touches none of its goals (B-317); the Planner withdraws its own pending card in Core (B-318) and over MCP, with its prompt (B-318a); installing the designer leaves `git status` clean (B-319); the designer's preview-state switcher out of the screen (B-320). Plan `docs/backend/plans/2026-12-21-l2-waiting-for-you.md` (kept: F-196 and the live checks are open); the API protocol is 2 (`crates/shadows-http/src/version.rs`) | B-316 to B-320, B-318a | `e94efa9` |
| #88 | L4, a stopped or cut attempt's work saved and put back: an attempt that ends without a commit has its files saved (B-321); the next attempt gets them back (B-322); recovery saves what a dead daemon left (B-323); the executor and the Planner are told (B-324); an attempt's files by path (B-325); a check names the task whose files stopped it (B-326). Plan `docs/backend/plans/2026-12-21-l4-save-a-stopped-attempt.md` at `7c3ad7c6` (its web half, F-200 and F-201, is in `docs/frontend/stages.md`) | B-321 to B-326 | `7c3ad7c6` |

Replaced or dropped without being built: B-97, B-98, B-119 (by slice 2), B-102, B-110 (with the
critic), B-112 (by the Planner's judgment), B-115, B-116 (by B-125 and B-126). Their entries are in
this file at `db760593`.

### Known and left

- A delivery whose turn started but whose link keeps failing on storage retries without a bound and
  holds back every group's turn endings until it links (`crates/core-messages/src/deliveries.rs`);
  bounding it would drop a running turn's reply. Dispatch of other groups continues. A start that
  keeps failing is refused after three tries (`docs/backend/stages.md` at `753b26a4`).
- `Plans::owner_thread` (planner context spec §6, slice 4) waits for messaging slice 3.
- Structure and depth slices 1 to 5 ran on a real provider on 2026-11-18 (`docs/evidence/2026-11-18-structure-and-depth-live.md`); the FastAPI example and the two-layers-at-one-place refusal were not run live.
- Recorded acceptances: §10 of the AYLUL agents design (2026-11-03, desktop app); planner context slices
  1 and 2 (evidence `docs/evidence/2026-11-04-planner-context-probe.md` at `4031168f`); slice 2's language servers on
  `testing4` (2026-11-13); slice 4's browser acceptance on `testing4` (2026-11-14, B-149); slice 6's
  browser acceptance on `testing6` (2026-11-16, B-118); executor choices in the browser (2026-11-18, B-159).
- Slice 4's live tests ran on 2026-11-18 (`docs/evidence/2026-11-18-slice-4-live.md`): 7 pass; `live_executor_asks_about_a_planned_consumer` failed and passes since the fix in `docs/backend/stages.md` at `753b26a4`.
- Slice 6's live test (`stop_control_live`) and its evidence file were dropped (Mohammed, 2026-11-16).
- B-150 keeps its own per-thread message queue beside Turns' queue; reusing Turns' queue needs the executor session restored by thread.
- The web derives "stopped on the additions cap" itself; a Core field on `TaskRun` should own it.
- When the file check of B-167 (`docs/backend/stages.md` at `7b7abec`) is skipped (no project folder, first listing running), the Planner is not told; it saw a like edit refused before and could not tell why.
- TypeScript's language server is `tsc --lsp` (TypeScript 7); on a machine with TypeScript 6 a TypeScript task's `contract` check is `not_run` with the server's error line (`docs/evidence/2026-11-19-code-record-live.md`).
- The contract check's Go shapes (`(*X).m`) are tested on recorded gopls answers only; no live gopls run yet.
- A language server that exits is not started again until `shadows serve` restarts; until then `code_where` gives the record's half with `unchecked` and why (evidence, fifth run).
- A Planner's `Read` (Claude) and read-only sandbox (Codex) can read any file the account can, outside the project too; only its instructions keep it in the project. Accepted as is by Mohammed on 2026-11-18.
- A reviewer's denial of a Codex Git approval is not observed: `ask` routes every approval to Codex's `auto_review`, so a person cannot reject one (`docs/evidence/2026-11-23-codex-commit-recovery-live.md`; `docs/backend/stages.md` at `4d69977d`, B-196).
- The live check of a Codex conversation in `ask` (two Codex executors commit first time, `testing8`, 2026-11-24) is recorded in `docs/evidence/2026-11-23-testing8-go-python-live.md`; a full executor run on `testing8` is not yet repeated (`docs/backend/stages.md` at `e7b9332`, B-201).
- The executor menu in a browser offers `gpt-6.2-sol` (seen by Mohammed, 2026-11-28).
- Whether a model switch refused with a 403 (quota out) should skip that one model in the Claude Code catalog probe is open (`docs/backend/stages.md` at `e7b9332`, B-205).
- Project state keeps element-state facts beside stage and layout, and reads per plan; no measurement asked for the split or the batching (`docs/backend/stages.md` at `e7b9332`, B-223).
- Whether the provider form says a clipped catalog was clipped is Masada's decision; the field is on the wire (`docs/backend/stages.md` at `e7b9332`, B-227).
- The Planner's project switches (§23.9 PR 3c) left out, on purpose: a live session picking up a switch change without reopening; `CLAUDE.md` reaching a resumed or forked conversation; a skills folder left by a daemon that stopped with a session open, which stays until that thread opens again (plan `docs/backend/plans/2026-11-25-planner-project-switches.md` at `3b17985f`, Mohammed, 2026-11-25).
- The automated `planner_switches_live.rs` of B-235 is not written: the container had no `API_KEY_MINIMAX`. The acceptance is the browser run on Claude Code (`docs/evidence/2026-11-25-planner-switches-probe.md` at `3b17985f`).
- A broad write scope such as `todo/**` does not reach a nested part: the task shows under its root part only, not under a nested part it could write (`docs/evidence/2026-11-26-delivery-traceability-live.md`, finding 3).
- State reads each linked outcome whole to show its title; a title-only Design read would be cheaper (B-241).
- Of the five findings of B-242 (`docs/evidence/2026-11-26-delivery-traceability-live.md`, "Findings"), two were fixed before #78 merged: the Approve bar no longer says "Nothing blocks approval" for a plan missing its links (`40ca34be`), and the last-link refusal names the plan by its title (`7a6e3af2`). Open: the broad scope above, and an outcome linked only to pass the gate (the Planner's prompt asks against it; nothing stops a person). The fifth, a `**` scope shown unmapped, is the design.
- Outcome acceptance is not recorded by Shadows: no owner decides an outcome's acceptance items ([§18.3 OPEN](../core/specs/2026-10-03-project-planning-workspace-design.md#183-roadmap-outcomes), 2026-11-26; [future](../core/future.md)).
- Python checks left inconclusive by `__pycache__` (live-run finding 5 of `docs/evidence/2026-11-29-guided-mcp-tools-live.md`): the checks' owner; no task yet.
- The crate dependency table (`docs/backend/stages.md` at `6680cfd8`) holds production and build edges only: a dev-only edge between service crates is no longer checked, where the old `Cargo.lock` tests held it too. A test fake (`fake-acp`, `fake-codex`) is refused as a production edge.
- Native extensions (PR #83, `ec9a1dbe`): the capability matrix in [the native extensions spec](specs/2026-12-13-native-extensions.md) stays OPEN, since no real provider row ran (signed-in disposable profiles needed); F7's human run closes it. B13's live acceptance with Mohammed (testing11) is not run.
- B-289's two real-provider usage tests compiled and remain pending; Mohammed reserved them (`docs/backend/stages.md` at `2bdb2c81`).
- Performance (PR #85, `1e566ff`): the real `shadows serve` acceptance with a real provider (a user-authorized long reply, Stop, an approval, role switching) and the installed desktop WebView fallback were not run (`docs/evidence/2026-12-16-performance-results.md`).
- The desktop native bootstrap check fails at its older `POST /api/aylul/providers` fixture, whose body no longer matches Core's route (B-305, PR #85 at `1e566ff`); no task names it yet.
- Live-run fixes (`docs/backend/plans/2026-12-21-live-run-fixes.md` §3; decided by Mohammed on 2026-12-21): L2 is built in PR #87 (`e94efa9`). L4 is built in PR #88 (`7c3ad7c6`). L1's plan is approved and its tasks are in Now (B-330 to B-337). L3 makes language servers manifests (S3 moves there); it is not built and needs its own approved plan before it enters this file. Evidence: `docs/evidence/2026-12-21-nabd-live-run.md`.
- L2's live checks through `shadows serve` were not run (PR #87, `e94efa9`): the "Waiting for you" page with Planner cards, a Planner withdraw, and the 1440×900 state-bar check (B-320, with F-198). The plan `docs/backend/plans/2026-12-21-l2-waiting-for-you.md` stays for them and for F-196.
- L4 (PR #88, `7c3ad7c6`) ran live on Rasid on 2026-12-23: two attempts stopped mid-work, their files saved and put back, and a clash refused. Left:
  - Not run live: a start confirmed without the saved files, and a daemon killed during a save. Tests cover both.
  - Start on a task already marked done opens a new attempt with no question.
  - After the person stops an attempt the Planner started, the Planner starts no later task until it is asked. Whether its notice should say more is not decided.

## Open

B-244 to B-248 are done and shipped in PR #79 (`6680cfd8`), so the backend review fixes have no task
left; their entries are in `docs/backend/stages.md` at `6680cfd8`. B-199 is open, paused: the
`testing8` run is finished and its findings below remain. The tasks that PRs #75 to #83
delivered are in the Shipped table, and their open remainders are in Known and left. B-262
is the one external-agent task left open, in its section above. B-290, the Rasid run's live acceptance, is the one task of that run left open, in its section at the end.

### B-199 · Finish the testing8 live run, and the findings it left

- Status: the run is finished (2026-11-23): all 14 tasks judged done, both programs run end to
  end on one data file (Go 8 packages pass, pytest 39 passed). The findings below remain.
- Findings, not fixed ([evidence](../evidence/2026-11-23-testing8-go-python-live.md)):
  - Codex's sandbox cannot run the WindowsApps `python` alias, so executors report Python checks
    `not_run` (Shadows' own checks pass them). Accepted as is (Mohammed, 2026-11-28): it is the
    machine's setup, not Shadows. The alias is Python Install Manager's (or the Store's) app
    execution alias; the shims in `AppData\Local\Python\bin` come later in PATH. A project with its
    own venv is not affected: `.venv\Scripts\python.exe` is a plain program inside the project.
    Shadows does not look for a project's `.venv`; a check uses it only when its command names it.
    Not yet seen: whether the Planner writes a venv's path into a check when the project has one.
  - Every Codex executor's first `git add` is denied on `index.lock`, then approved: one extra
    round per task. Fixed in PR #76 (`e7b9332`).
  - A Codex start slower than `setup_wait` (20 s) because its model-list refresh timed out fails
    to open, and the reason is only in Codex's own log. Fixed in PR #76 (`e7b9332`).
  - Shadows' Codex model list did not offer `gpt-6.2-sol`. Fixed in PR #76 (`e7b9332`).
  - `live_the_claude_code_catalog_lists_each_models_efforts` failed; not examined. Passes signed in
    in PR #76 (`e7b9332`); the 403 question is in Known and left.
  - pyright is not installed on this machine (each Python contract is `unchecked`).
  - Codex's sandbox could not copy a fixture into its temporary folder (`PermissionError`), so an
    executor's subprocess test did not run there.
  - The sandbox findings are Codex's only: a Claude Code executor on the same project ran pytest,
    copied into a temp folder and committed with no denial (`6a662f5`).
  - The Planner counted 15 tasks; the plans hold 14.
- Done when: each finding is fixed, accepted or moved to future.

## External agents like the Planner (B-262)

Spec: [external connections, "An external agent works like the Planner"](specs/2026-11-18-external-agent-connections-design.md#an-external-agent-works-like-the-planner-mohammed-2026-11-28)
and [§24.2](../core/specs/2026-10-08-approval-authority-design.md) (an external agent never
approves). Every decision there is Mohammed's (2026-11-28). Shared request:
[`2026-11-28-external-agents-like-the-planner.md`](../shared/requests/2026-11-28-external-agents-like-the-planner.md);
accepted by Masada on 2026-11-28 (`c53ea0df`). Its tasks B-249 to B-268 and F-153 to F-157 are
on `main` in PR #80, and their entries are in `docs/backend/stages.md` at `ec50f66f`.

Rules for every task here:
- An external agent is a `GrantKind::Project` grant, the one its connection selects for the
  call's `project_id` (`Grants::external_project`). It proposes, writes plans and runs tasks;
  it never approves: `vision_approve`, `map_approve`, `roadmap_approve`, `plan_approve` and
  `Design::planner_approver` keep refusing it.
- Where a Planner call records `principal_kind: "Thread"` with its thread id, an external call
  records `principal_kind: "Grant"` with its grant id (as `Writer::External` already does).
- Scopes, checks and the executor's own approvals do not change for an external caller.
- No Planner takes over an externally written plan, and no notice goes to any thread for it.
- Shadows never wakes an external agent and keeps no address for it; the agent waits
  (`task_wait`, or its client's Stop hook on the HTTP route). The clients are Claude Code and
  the Codex desktop app (Mohammed, 2026-11-28).

Not owned, so left out:
- `project_change_note` records a `ProjectChange` entry in the Planner's thread
  (`Turns::note_change`). An external agent has no thread, and no service owns where its note
  would go. It stays out of the external inventory until the controller names an owner.
- Questions an executor asks a plan's author (`task_question`) for an external plan are not in
  the spec; they keep today's path.

### B-262 · Acceptance: an external agent takes a project from idea to done tasks

- Status: todo. Its needs (B-249 to B-261, and the web tasks F-153 to F-157) are on `main` in PR #80
  (`ec50f66f`); the three live runs need Mohammed and the Claude Code and Codex clients.
- Owner: the controller with Mohammed; no code.
- Run, on a fresh `testing` project through `shadows serve` and the browser:
  1. Claude Code connected from Settings with its `asyncRewake` Stop hook: it proposes vision,
     map and roadmap; Mohammed approves each with the button; it writes and starts a plan; the
     hook wakes it with each attempt's report and it judges it.
  2. The Codex desktop app with its Stop hook: busy while it waits, answered with the report;
     an attempt longer than the hook's timeout leaves its report for the next wait.
  3. An attempt that ends with no one waiting shows as waiting for its author; the next wait
     answers it at once.
- Done when: `docs/evidence/<date>-external-agents-like-the-planner-live.md` records the three
  runs and their findings.

## Improvements from the Rasid run (B-285 to B-290)

Plan: [improvements](plans/2026-12-07-improvements.md), approved by Mohammed on 2026-12-07.
Specs: [executors §4 "What an attempt spent" and §5.4 "The wait is visible"](specs/2026-11-08-executors-design.md);
[guided MCP tools §6](specs/2026-11-28-guided-mcp-tools-design.md#6-a-large-plan-read-and-edited-in-parts-mohammed-2026-12-07).
Shared request: [`2026-12-07-improvements.md`](../shared/requests/2026-12-07-improvements.md),
accepted 2026-12-07. Web plan: `docs/frontend/plans/2026-12-07-improvements.md` at `2bdb2c81`.

Rules for every task here: the plan's "Global Constraints", and its task section is the task's
full text (files, interfaces, tests, commands).
The order below is the build order; B-290 runs last.

### B-290 · Acceptance: the Rasid gaps, live
- Status: todo
- Plan: docs/backend/plans/2026-12-07-improvements.md#b-290--acceptance-the-rasid-gaps-live
- Owner: Mohammed; live acceptance.
- Needs: B-285 to B-289 and F-165 to F-167 built
- Done when: `docs/evidence/<date>-improvements-live.md` records the plan's six runs
