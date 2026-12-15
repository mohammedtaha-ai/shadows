# Native extension discovery and agent access Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Browse the configured Claude Code and Codex marketplaces inside Shadows and expose only verified runtime capabilities to the chosen project roles.

**Architecture:** AppCore wires native profiles into the existing Extensions instance. Extensions owns catalog reads, decisions and receipts, Harness composes the approved inputs and shadows-agent applies them before launch. HTTP translates the same service methods, and the existing Grants service keeps exclusive authority over Shadows tools.

**Tech Stack:** Rust 1.94+, SQLx 0.9, SQLite, Tokio, shadows-process, axum, utoipa, Claude ACP and Codex app-server.

**Spec:** [Core policy](../specs/2026-12-13-native-extensions.md) · [wire types and flow](../../shared/requests/2026-12-13-native-extensions.md) · [approved Extensions reference](../../frontend/specs/2026-12-13-native-extensions/README.md) · [web plan](../../frontend/plans/2026-12-13-native-extensions.md)

## Global Constraints

- Review draft at `3363ed21`. Visual approval does not authorize implementation. Accept the shared request and publish tasks to `docs/backend/stages.md` before implementation.
- Begin at `crates/shadows-core/src/app.rs`. Read the relevant service contracts and existing [harness rules](../../core/specs/2026-09-24-harness-controls-design.md). LSP for symbols. No new service, second application root or CLI execution in HTTP.
- Use the configured `codex` dedicated home and effective `claude-code` user profile. Keep native packages and updates with the CLI. Preserve the local AYLUL library and project switches. No edits to CLAUDE.md, agent definitions, global feature flags or a developer's live plugin inventory during tests.
- Reads 15 s, writes 90 s, stdout 16 MiB, stderr 64 KiB, in-memory freshness 60 s. Page default 40, maximum 100. Search at most 160 characters. Access writes contain 1–100 unique item/role changes.
- Person-only operations. Always scope grants from stored thread facts. Keep tokens and CLI output out of responses, logs, snapshots and fixtures. No auto-consent, auto-update worker or silent retry.
- Provider fixtures are synthetic or redacted. Real install and launch checks use authorized, disposable profiles. Never treat a fake transport or an installed flag as live proof.

## Review Focus

1. A Claude listing succeeds while Codex stalls. Installed items and unrelated writes stay usable. B2.
2. Same display name in two markets, or profile changes after review. Never act on a replacement. B3 and B5.
3. Death after spawn or lost response. Exactly one launch and a visible uncertain outcome. B4 and B5.
4. Keep exact revocation available offline. After a revocation the next opening, resume or fork carries the current selection and is never refused for the change. B6–B8.
5. A resumed linked designer and an independent designer share preferences but keep different grants, even with a Planner using the other CLI. B9.

---

## File map and task conventions

All paths in task packets start at `crates/` unless prefixed by `docs/` or `api/`. Braces expand paths. Each Create/Modify/Test set plus the following named bundles is the task's Touch list. Commands run at the repository root. Every task updates the touched owners' existing `contract.yaml` (HTTP uses `shadows-http/src/contract.yaml`), `docs/codebase/README.md` and its approved stage entry. Record public operations under `functions` and transaction methods under `shared_in_transaction`. Do not widen an architecture allowance to make a test pass.

| Bundle | Responsibility and files |
|---|---|
| HTTP | `shadows-http/src/{native_extensions,lib,openapi,routes/core,routes/mod,failure/other}.rs`, `shadows-core/src/{lib,error}.rs`, `shadows/tests/{openapi,openapi/read_only}.rs`, `api/openapi.json`. Register one native route group, reuse existing guard, public re-exports, rejection and error mappings. |
| Native | `core-extensions/src/{lib,model,error}.rs` exposes the service and public types. Each dedicated job below owns its private implementation. `core-extensions/src/store/mod.rs` declares private stores only. |
| DB | `core-db/contract.yaml`, `core-db/tests/{migration_checksums.rs,fixtures/base_migrations.sha384,storage_contract/schema.rs}`, `shadows/tests/architecture/table-owners.txt`. Use next available migration numbers, LF SHA-384 of new SQL only, exact table inventory and owner `extensions` for B4/B6 or `harness` for B7. Baseline 95 entries through 0096. |
| Runtime | `core-harness/src/{live,setup,sessions,fork}.rs`, `shadows-agent/src/connection.rs`, `core-extensions/src/native_policy.rs`, `docs/core/specs/2026-09-24-harness-controls-design.md`. Limit amendments to the proven provider/role combinations. |

Test snippets are assertions inside named tests. Helpers introduced by B1 live in `shadows/tests/fixtures/native.rs` and expose real AppCore methods, typed HTTP requests and an argv-recording fixture. Use a new `test_app_with_native` fixture over the current AppCore test assembly, exposing the same production service with a configured fake binary. Modify `shadows/tests/fixtures/app.rs` and `shadows-core/src/testing/mod.rs` in B1 for this constructor if required. No product bypass. In B1 model `NativeProfiles` as the configured Claude executable plus optional Codex executable/home pair. Use `NativeCli::{ClaudeCode,Codex}`, `NativeRole::{Planner,UiUx}`, `NativeStatus` for page status, `Inventory` for detail completeness and `ChangeState` for receipt state. Test shorthand `cli` is `NativeCli`, `ext` is `&Extensions`, `p` is `ProjectId`. Public async operations below return `Result<T, ExtensionsError>` unless another error is named. DTOs have exactly the fields in the shared request. Keep a small enum for roles in Extensions, mapping from persisted thread origin in Harness. Do not introduce an Extensions → Harness dependency.

### Verification and commit protocol

The final green step of every task includes the focused command again, the backend [per-commit rules](../AGENTS.md#rules-for-the-builder-and-the-fixer), `cargo test -p shadows-core --test contracts`, `cargo test -p shadows --test architecture --test codemap` and `git diff --check`. Run both Clippy variants, rustfmt and the 100-character CI check. DB includes `cargo test -p core-db --test migration_checksums --test storage_contract`. HTTP includes the following PowerShell sequence and a review of only intended route/schema changes.

```powershell
$env:UPDATE_OPENAPI = '1'
try { cargo test -p shadows --test openapi } finally { Remove-Item Env:UPDATE_OPENAPI }
cargo test -p shadows --test openapi
git diff -- api/openapi.json
```

After green, stage only the task's explicit paths using `git add --`, inspect `git diff --cached --check` and commit with the listed subject. Keep the single root build cache. Full branch gate once before a PR.

### Task B1: Browse the Claude marketplace from a regular project installation

**Needs:** Accepted shared request. No AYLUL prerequisite.

**Files:**
- Create: `core-extensions/src/{native_catalog,native_cli,claude_catalog}.rs`, `shadows-http/src/native_extensions.rs`, `shadows/tests/{native_catalog,fixtures/native}.rs`, `fake-acp/src/native_plugins.rs`
- Modify: Native + HTTP, `shadows-core/src/{app,testing/mod}.rs`, `shadows/tests/fixtures/app.rs`, `fake-acp/src/main.rs`
- Test: `shadows/tests/native_catalog.rs` (new)

**Interfaces:**
- Consumes: `StartConfig.{harness_path,codex_path,codex_home}`, `AppCore::build_aylul_owners`, `shadows_process::spawn`, `ProcessSpec`.
- Produces: `Extensions::with_native(storage: Arc<Storage>, secrets: Arc<Secrets>, agents: Arc<Agents>, home_root: Option<PathBuf>, profiles: NativeProfiles) -> Arc<Self>` and `async Extensions::native_page(&self, cli: NativeCli, filter: NativeFilter) -> Result<NativePage, ExtensionsError>`. GET catalog.

- [ ] **1. Write `claude_catalog_is_scoped_and_paged`** in the named test target. Script 41 distinct items with repeated appearances across installed and available lists, distinct marketplaces sharing a title, a path and a credential canary. Read both tabs over HTTP with AYLUL absent.

```rust
assert_eq!(first.items.len(), 40);
assert_eq!(second.items.len(), 1);
assert_ne!(first.items[0].key, first.items[1].key);
assert!(!body.contains("CANARY") && !body.contains("installPath"));
```

- [ ] **2. Prove red.** Run `cargo test -p shadows --test native_catalog`. Expect missing GET or 404.
- [ ] **3.** Wire `NativeProfiles` from StartConfig in AppCore once. Preserve the four-argument `Extensions::new` for unconfigured callers via delegation. Reuse the same Arc in AylulOwners and Harness. In tests inject only a fixture executable and temporary homes via existing assembly. Dispatch fake-acp fixture commands before ACP handshake.
- [ ] **4.** Implement private `NativeProfiles::run(&self, cli: NativeCli, request: NativeRequest) -> Result<Vec<u8>, NativeFailure>` in native_cli.rs. Use allowlisted arguments, empty stdin, neutral cwd, concurrent capped pipe drains, deadline and whole-child cleanup. Parse only JSON. Never put raw stderr or argv secrets in errors. Verify invalid UTF-8, overflow, stream flood and timeout.
- [ ] **5.** Implement `ClaudeCatalog::decode(bytes: &[u8]) -> Result<Vec<NativeItem>, NativeFailure>` for `plugin list --available --json` and the independent `plugin list --json`. Join by package, market and exact scope, keeping ambiguous scopes read-only. Order, search, cache and bind the cursor per shared contract. Expose the GET with installed and marketplace tabs. Return explicit unsupported status for unimplemented combinations.
- [ ] **6. Verify.** Rerun `cargo test -p shadows --test native_catalog`. Expect 41 unique rows across two pages, omitted private data, stable paging, no SQLite writes or package imports. Apply the plan's verification protocol.
- [ ] **7. Commit.** `git commit -m "feat(extensions): browse Claude marketplace through Core"`

### Task B2: Discover the configured Codex market without blocking Claude

**Needs:** B1

**Files:**
- Create: `core-extensions/src/codex_catalog.rs`
- Modify: `core-extensions/src/{native_catalog,native_cli}.rs`, `fake-acp/src/native_plugins.rs`, `shadows/tests/fixtures/native.rs`
- Test: `shadows/tests/native_catalog.rs`

**Interfaces:**
- Consumes: B1 `Extensions::native_page` and `NativeProfiles::run`.
- Produces: `CodexCatalog::decode(bytes: &[u8]) -> Result<Vec<NativeItem>, NativeFailure>` and the same GET with `cli=codex`.

- [ ] **1. Write `stalled_codex_does_not_hide_installed_or_claude`** in the named test target. Delay the available command past deadline. Complete a Codex installed read, a Claude read and an unrelated write before the timeout. Record the child profile as a fixture boolean.

```rust
assert!(fixture.used_dedicated_home());
assert_eq!(installed.items.len(), 1);
assert_eq!(claude.status, NativeStatus::Ready);
assert_eq!(timed_out.status, NativeStatus::Timeout);
assert_eq!(fixture.live_children(), 0);
```

- [ ] **2. Prove red.** Run `cargo test -p shadows --test native_catalog`. Expect Codex unsupported and no dedicated child.
- [ ] **3.** Obtain a bounded, redacted list shape from the configured version or its shipped schema. Record exact field variants in the decoder fixtures. Keep unsupported status for an unknown shape. Use `plugin list --available --json` and `plugin list --json` with the dedicated home. Do not fall back to Desktop or experimental app-server endpoints.
- [ ] **4.** Key single-flight reads by CLI, profile and discovery type. A cancelled waiter cannot leak a subprocess. Cache valid snapshots only. Keep stale content visibly marked on refresh failure and disable its actions. Test missing paired configuration, forms of missing version, invalid JSON, stale cursor, simultaneous waiters and provider logout.
- [ ] **5. Verify.** Rerun `cargo test -p shadows --test native_catalog`. Expect one child per identical read, no cross-provider stall, actionable failure if real output remains unverified. Apply the plan's verification protocol.
- [ ] **6. Commit.** `git commit -m "feat(extensions): isolate Codex catalog discovery and timeouts"`

### Task B3: Inspect native packages, skills and MCP without loading them

**Needs:** B1–B2

**Files:**
- Create: `core-extensions/src/{native_detail,native_policy}.rs`, `shadows/tests/native_inventory.rs`
- Modify: Native + HTTP, `core-extensions/src/{native_catalog,claude_catalog,codex_catalog}.rs`, `fake-acp/src/native_plugins.rs`
- Test: `shadows/tests/native_inventory.rs` (new), `shadows/tests/native_catalog.rs`

**Interfaces:**
- Consumes: `native_page(cli, filter)`, provider-specific installed inventories and authoritative native component metadata.
- Produces: `async Extensions::native_detail(&self, cli: NativeCli, key: &str) -> Result<NativeDetail, ExtensionsError>`, `NativePolicy::classify(&self, item: &NativeItem, role: NativeRole) -> NativeRule`, GET detail and both inventory tabs.

- [ ] **1. Write `component_identity_and_unknown_inventory`** in the named test target. Give two publishers a skill called layout. Include an installed Claude package reporting zero components despite conflicting inventory. Assert no server, hook or plugin starts.

```rust
assert_ne!(a.key, b.key);
assert_eq!(a.parent_key.as_deref(), Some(parent.key.as_str()));
assert_eq!(ambiguous.inventory, Inventory::Unknown);
assert_eq!(fixture.component_starts(), 0);
```

- [ ] **2. Prove red.** Run `cargo test -p shadows --test native_inventory --test native_catalog`. Expect missing detail or empty component inventory interpreted as success.
- [ ] **3.** Use verified structured provider metadata. Allow bounded reads only of known manifest fields under canonical provider-owned roots when authorized by profile provenance. Reject links, junction escapes, traversal, malformed or duplicate qualified names and system paths. No generic disk scan. Do not return command strings, env or raw manifests. Omit unproven actions.
- [ ] **4.** Project the shared identity and revision tuples. A grouped plugin keeps exact parent keys for skills and MCP. Verify CLI, profile and item together on detail lookup even after cache expiry. Report inherited, unavailable and provider-managed state separately. A role starts blocked until B7 or B8 proves a concrete delivery method. Add tests for the same display name across markets, incomplete component reporting, markdown/HTML descriptions and untrusted icon URLs.
- [ ] **5. Verify.** Rerun `cargo test -p shadows --test native_inventory --test native_catalog`. Expect safe display metadata, stable parents and no false per-role permissions. Apply the plan's verification protocol.
- [ ] **6. Commit.** `git commit -m "feat(extensions): expose verified native component inventory"`

### Task B4: Record native changes and deliver reviewed Claude install and removal

**Needs:** B3

**Files:**
- Create: `core-db/migrations/0097_native_extension_changes.sql`, `core-extensions/src/{native_changes,store/native_changes}.rs`, `shadows/tests/native_changes.rs`
- Modify: Native + DB + HTTP, `core-extensions/src/{native_cli,native_policy,store/mod}.rs`, `shadows-core/src/app.rs`, `fake-acp/src/native_plugins.rs`, `shadows/tests/fixtures/native.rs`
- Test: `shadows/tests/native_changes.rs` (new), DB tests

**Interfaces:**
- Consumes: B3 reviewed detail, `CommandContext::user/classify/record_command` and `Storage::write_txn`.
- Produces: `async Extensions::change_native(&self, cli: NativeCli, request: NativeChange) -> Result<NativeReceipt, ExtensionsError>`, `native_receipt(&self, cli: NativeCli, id: &str)` and `reconcile_native(&self, cli: NativeCli, original_id: &str, command_id: String)`, both async returning the same result type. Three change routes.

- [ ] **1. Write `crash_after_spawn_never_reinstalls`** in the named test target. Use a fixture that installs once then drops the response. Reopen the database. Replay the same ID, submit a different payload and reconcile with a fresh ID.

```rust
assert_eq!(replayed.state, ChangeState::Unknown);
assert_eq!(changed_status, 409);
assert_eq!(observed.state, ChangeState::ObservedPresent);
assert_eq!(fixture.install_count(), 1);
```

- [ ] **2. Prove red.** Run `cargo test -p shadows --test native_changes`. Expect missing receipt API or second launch.
- [ ] **3.** Add `native_extension_change` keyed by command ID with provider/profile, opaque package key, action, expected revision, sanitized status/reason and timestamps. A partial unique index protects unresolved changes per provider profile/package. Claim and record the receipt reference in one short transaction under `NativeExtensions/global` using kind `extension.native_change` schema 1. Classify before discovery and again in the writer. Replay reads current receipt. Changing any submitted fact conflicts. Update DB pins to 96 entries at this baseline.
- [ ] **4.** Implement a per-profile supervised operation. Recheck permitted actions and fresh identity under its mutation lock, claim, run outside all SQLite transactions, verify the installed state and finalize by conditional update. On server recovery mark abandoned running claims unknown. Handle lost HTTP clients, duplicate concurrent requests, unrelated writes during a slow CLI and failure to persist the result. Never auto-run a lost operation.
- [ ] **5.** Use exact reviewed `plugin install NAME@MARKET --scope user --json` or `plugin uninstall NAME@MARKET --scope user --keep-data --json`. Reject option-like selectors, unreviewed source, project/local-only collisions and any install incompatible with managed openings. No `-y`. Surface native setup when additional confirmation is required. Advertise only verified actions.
- [ ] **6.** Map GET status to a database read. Implement POST reconcile as a separately fingerprinted read of installed state with a recorded observation. Never launch an installer on this route. Unknown stays blocked on read failure. Explicitly test restart, no-receipt 404, concurrent check during running, uninstall cancellation and disabled native mutations from MCP.
- [ ] **7. Verify.** Rerun `cargo test -p shadows --test native_changes`. Expect one side effect, deterministic conflicts, safe recovery and exact schema inventory. Apply the plan's verification protocol.
- [ ] **8. Commit.** `git commit -m "feat(extensions): track reviewed Claude plugin changes and recovery"`

### Task B5: Manage Codex installations through the dedicated profile

**Needs:** B4

**Files:**
- Create: `shadows/tests/native_codex_changes.rs`
- Modify: `core-extensions/src/{native_cli,native_changes,native_policy,codex_catalog}.rs`, `fake-acp/src/native_plugins.rs`, `shadows/tests/fixtures/native.rs`
- Test: `shadows/tests/native_codex_changes.rs` (new), `shadows/tests/native_changes.rs`

**Interfaces:**
- Consumes: B4 change and receipt methods, B2 configured home, B3 identity.
- Produces: `NativeRequest::codex_args(&self) -> Result<Vec<String>, NativeFailure>`. B4 routes for the Codex profile with unchanged wire types.

- [ ] **1. Write `switched_profile_rejects_reviewed_install`** in the named test target. Review superpowers in A, switch the configured home to B with an identically named item, then replay the stale review. Test the positive path and a removal in A separately.

```rust
assert_eq!(stale_status, 409);
assert_eq!(fixture.writes_in_profile("B"), 0);
assert_eq!(fixture.writes_in_profile("A"), 2);
assert_eq!(fixture.claude_writes(), 0);
```

- [ ] **2. Prove red.** Run `cargo test -p shadows --test native_codex_changes --test native_changes`. Expect Codex actions absent.
- [ ] **3.** Allow exact structured `plugin add NAME@MARKET --json` and `plugin remove NAME@MARKET --json` in the configured dedicated home only. Check source and version, active CLI support, session containment and exact affected profile before launch. Block an ambiguous provider selector. Recheck installed state after completion. Keep the browser usable on unsupported commands or auth requirements.
- [ ] **4.** Invalidate all affected snapshots and selected component revisions after successful mutation or external update. Keep the other provider intact. Test removed-parent dependencies, malformed success output, same command replay after item disappearance and concurrent requests with different IDs for a single item. Confirm no Shadows package folder was created.
- [ ] **5. Verify.** Rerun `cargo test -p shadows --test native_codex_changes --test native_changes`. Expect only A changes, no background updater, no application feature flag changes. Apply the plan's verification protocol.
- [ ] **6. Commit.** `git commit -m "feat(extensions): manage Codex packages in their configured profile"`

### Task B6: Save project access using explicit role and provider identity

**Needs:** B3–B5

**Files:**
- Create: `core-db/migrations/0098_native_extension_access.sql`, `core-extensions/src/{native_access,store/native_access}.rs`, `shadows/tests/native_access.rs`
- Modify: Native + DB + HTTP, `core-extensions/src/{native_policy,native_changes,store/native_changes,store/mod}.rs`, `shadows/tests/fixtures/native.rs`
- Test: `shadows/tests/native_access.rs` (new), `core-extensions/tests/library.rs`, DB tests

**Interfaces:**
- Consumes: B3 classification and revision, B4 command protocol, `Projects::require_live_in`. Use explicit test support for a synthetic scoped provider until production evidence exists.
- Produces: `async Extensions::native_access(&self, project: &ProjectId, cli: NativeCli) -> Result<NativeAccess, ExtensionsError>` and `async Extensions::set_native_access(&self, project: &ProjectId, cli: NativeCli, edit: AccessEdit) -> Result<AccessSaved, ExtensionsError>`. GET and PUT project access.

- [ ] **1. Write `access_is_atomic_and_replay_precedes_inventory`** in the named test target. Two tabs edit revision 0. First enables a Designer skill, second submits a stale delta. Send a mixed blocked and allowed delta. Then take inventory offline and replay the first ID.

```rust
assert_eq!(first.revision, 1);
assert_eq!((stale_status, mixed_status), (409, 422));
assert_eq!(replay.revision, first.revision);
assert_eq!(fixture.assignments(), vec![("p1", "codex", "ui_ux", "layout")]);
```

- [ ] **1a. Write `offline_revoke_uses_saved_revision`.** Grant layout r2, remove it outside Shadows, restart with no cached catalog and fail discovery. Fetch access, then measure CLI calls only across the revoke and its replay. Also try a wrong role, new r3 installation, replaced profile, concurrent regrant and a mixed enable/revoke while offline.

```rust
assert!(!access.complete && access.rules.is_empty());
assert_eq!(access.saved[0].item_key, "layout");
assert_eq!(access.saved[0].item_revision, "r2");
assert_eq!((revoked.revision, replay.revision), (2, 2));
assert_eq!(fixture.cli_calls(), calls_before_revoke);
assert_eq!(stale_regrant_status, 409);
assert!(mixed_failed && original_survived_mixed_edit);
```

- [ ] **2. Prove red.** Run `cargo test -p shadows --test native_access`. Expect missing project access operation.
- [ ] **3.** Add `native_access_revision` keyed by project, CLI and profile plus `native_extension_access` keyed additionally by item and role. Store approved item revision and installation generation. Only enabled rows exist. Resolve project IDs through Projects. Maintain local tables and defaults untouched. Update DB pins to 97 entries at this baseline.
- [ ] **4.** Add `native_package_generation` keyed by CLI/profile/package in the same migration. Store a per-package generation for observed removal, reinstall and verified content changes. B4/B5 finalization invalidates affected access in the same write. Reads join no foreign tables. On externally changed or missing inventory, show stale rows as blocked and permit clearing an exact existing stale grant even if new grants are disabled. A same-version reinstall lacking trustworthy installation identity remains blocked. A read only compares observed identity. Persist a new generation on the next explicit change, never on GET.
- [ ] **5.** Classify under `Project/<id>` with `extension.native_access` and normalized CLI/profile/revision/sorted delta. Record a serialized AccessSaved value with project, CLI, profile and committed revision as the command outcome. Replay returns that acknowledgement before discovery. Fresh eligibility comes from a separate GET. Reject duplicate pairs, removed project, wrong role, forged profile, unverified children and conflicting parent grants. Recheck DB generation and optimistic revision in one serialized write. Never hold it over a CLI call.
- [ ] **5a.** In `store/native_access.rs` read `NativeAccess.saved: Vec<SavedGrant>` and the access revision together, ordered by item key and role. Project from enabled rows only, keeping the original approved revision even when the live rule is absent or different. Display stale decisions independently of live rules. No synthetic installation or persisted package contents.
- [ ] **5b.** In `native_access.rs` route all-false deltas through the same replay and optimistic write path without discovery. Match the stored project, CLI, profile, item, role and approved revision on each deletion. Refuse any missing or changed row with 409 for a new command. Apply a successful batch once. Replays precede existence checks. Never resolve a replacement by name. In mixed batches fully verify every enable before any deletion.
- [ ] **6.** Prove independent CLI/role/project rows, one revision increment per effective batch, idempotent replay, stale deletion, command conflicts, read-only GETs, simultaneous tabs and rejection of a project plugin through the old AYLUL switch endpoint.
- [ ] **7. Verify.** Rerun `cargo test -p shadows --test native_access`. Expect atomic decision results, exact replay identity and no cross-role bleed. Apply the plan's verification protocol.
- [ ] **8. Commit.** `git commit -m "feat(extensions): persist revisioned project agent access"`

### Task B7: Apply verified Claude inputs before a Planner or designer starts

**Needs:** B6. The Claude runtime amendment was approved by Mohammed on 2026-12-14 without per-session records: an access change applies at the next opening, and resume and fork are never refused because extensions changed ([spec](../specs/2026-12-13-native-extensions.md#access-changes-and-existing-conversations)). No migration, no session digest, no prior-session comparison.

**Files:**
- Create: `core-extensions/src/native_opening.rs`, `shadows-core/tests/native_claude.rs`
- Modify: Runtime, `core-extensions/src/{lib,native_access,model}.rs`, `shadows-core/src/lib.rs`, `shadows-agent/src/{claude,acp/session,acp_tests}.rs`, `shadows/tests/{planner_switches,design_sessions}.rs`
- Test: `shadows-core/tests/native_claude.rs` (new), `shadows/tests/planner_switches.rs`, `shadows-agent/src/acp_tests.rs`

**Interfaces:**
- Consumes: B6 pinned decisions, `Setups::for_opening`, `Setups::for_designer`, `SessionSetup`, existing managed agent installation check and Grants.
- Produces: `async Extensions::native_opening(&self, project: &ProjectId, cli: NativeCli, role: NativeRole) -> Result<NativeOpening, ExtensionsError>`. `NativeOpening` contains verified provider references, skill selectors and MCP specs. Keep operational fields out of serialization and Debug. B8 consumes the same method.

- [ ] **1. Write `claude_preload_does_not_authorize_siblings`** in the named test target. Use a synthetic package with two skills, a server and a marker hook. Select only one skill, then inspect the actual setup and spawned invocation.

```rust
assert_eq!(visible, ["fixture:layout"]);
assert!(!other_role.can_call("fixture:layout"));
assert_eq!(fixture.hook_starts(), 0);
assert!(!fixture.project_agent_changed());
```

- [ ] **1a. Write `revoked_item_is_absent_from_the_next_resume`** in native_claude.rs. Approve a Planner skill, complete a native turn, revoke the assignment, then resume the same conversation and open a first Planner fork. Both open normally with the old native ID, and the new setup carries the current (empty) selection. An empty selection resumes without marketplace network access.

```rust
assert!(resumed.is_ok() && forked.is_ok());
assert_eq!(resumed_setup.native_items(), 0);
assert_eq!(history_after, history_before);
```

- [ ] **2. Prove red.** Run `cargo test -p shadows-core --test native_claude --test planner_isolation`. Expect the selected skill missing from the setup.
- [ ] **3.** In `Sessions::open_selected`, after `SessionStart` selection and before spawning the adapter or issuing a grant, call `Extensions::native_opening` for the stored role on every open, resume and fork. Skip marketplace discovery for an empty selection. Revalidate installation identity, dependency closure and content. Build an immutable provider reference from safe verified paths only. Fail closed if a mutable reference could be swapped before use: an item that fails verification is left out with its reason, it never broadens access, and it never refuses the conversation. Preserve the designer fork refusal. Limit this to ordinary project Planner and designer sessions.
- [ ] **4.** Merge explicitly verified Claude plugin references, qualified skills and MCP names into session setup alongside existing local switches. Deny collisions with `shadows` or duplicate provider/local tool names. Check the pinned ACP options and effective settings sources for both paths. Do not rewrite the user agent markdown, pass through all user plugins, or use a prompt as enforcement. Preserve Planner CLAUDE.md semantics and Claude designer setup recovery.
- [ ] **5.** Exercise ambient plugin hooks, unselected sibling invocation and disabled skills on an isolated real adapter as well as fake ACP. If no isolated route exists, implement and test the blocked or provider-wide branch for that row. Record why in native_policy and the owner spec. Distinguish a verified individual reference from a package-wide switch. No unverified row is grantable.
- [ ] **6.** Amend the harness controls spec with the approved rule: native inputs are resolved at every opening, and an access change never refuses a resume or fork. Run `cargo test -p shadows --test planner_switches --test design_sessions` and `cargo test -p shadows-agent --lib`.
- [ ] **7. Verify.** Rerun `cargo test -p shadows-core --test native_claude --test planner_isolation`. Expect selected-only visibility on verified paths and explicit refusal on every unsupported path. Apply the plan's verification protocol.
- [ ] **8. Commit.** `git commit -m "feat(harness): resolve scoped Claude extension inputs before launch"`

### Task B8: Verify Codex role isolation in the managed home

**Needs:** B7 shared opening interface and approval of any Codex policy amendment

**Files:**
- Create: `shadows-core/tests/native_codex.rs`
- Modify: Runtime, `core-extensions/src/{native_opening,codex_catalog}.rs`, `shadows-agent/src/{codex,codex/session,codex/connection}.rs`, `shadows-agent/tests/codex.rs`
- Test: `shadows-core/tests/native_codex.rs` (new), `shadows-core/tests/codex_session.rs`, `shadows-agent/tests/codex.rs`

**Interfaces:**
- Consumes: B7 `native_opening`, `CodexProgram::process_spec`, `CodexProgram::catalog_spec` and the Codex server inventory checks.
- Produces: `CodexProgram::apply_native(&self, spec: &mut ProcessSpec, setup: &SessionSetup) -> Result<(), ConnectionError>` and verified Codex rows in the B3 policy.

- [ ] **1. Write `codex_ignores_ambient_and_rejects_replaced_components`** in the named test target. Seed an ambient server and sibling plugin, swap the chosen plugin after approval, then open an executor and a designer. Verify both allowed and blocked rows.

```rust
assert_eq!(fixture.ambient_starts(), 0);
assert_eq!(fixture.executor_native_items(), 0);
assert!(replaced.is_err());
assert_eq!(fixture.grants_left_after_failure(), 0);
```

- [ ] **1a.** Repeat the B7 `revoked_item_is_absent_from_the_next_resume` case for Codex, and assert a native ID from a different profile is never resumed: `assert_eq!(other_profile_resume_calls, 0)`.
- [ ] **2. Prove red.** Run `cargo test -p shadows-core --test native_codex --test codex_session`. Expect missing profile-specific effective inputs or unhandled changed approval.
- [ ] **3.** Keep grantless catalog launch isolated. Apply only verified session-local inputs to the authenticated process before it starts. Preserve the dedicated home, exact Shadows server, approval controls, shell exclusions, disabled hooks, sandbox and untrusted project. Existing explicit designer MCP and built-ins must still work. No broad `features.plugins=true` fallback.
- [ ] **4.** Test provider native skill, plugin and MCP separately for Planner and designer. Reject any path requiring blanket enablement, a copied package, stale sibling approval or extra provider startup effects. In those cases return a precise blocked reason and no writable switch. Verify advertised and callable tools after startup, closing on mismatch. No opening should require marketplace network access.
- [ ] **5.** Probe a changed version, registry removal, resume, fork, different home and absent CLI. Record positive/negative adapter evidence per supported row or keep it unavailable. Run `cargo test -p shadows-agent --test codex` plus `cargo test -p shadows --test designer_code --test independent_design`.
- [ ] **6. Verify.** Rerun `cargo test -p shadows-core --test native_codex --test codex_session`. Expect pre-launch isolation, unchanged default launches and no authority on a replaced installation. Apply the plan's verification protocol.
- [ ] **7. Commit.** `git commit -m "feat(harness): enforce native Codex access per managed session"`

### Task B9: Exercise the full project and provider matrix

**Needs:** B7–B8. Pair with F7 for the final human run.

**Files:**
- Create: `shadows/tests/native_extension_flow.rs`, `docs/evidence/2026-12-13-native-extensions.md` (use actual run date)
- Modify: `shadows/tests/fixtures/native.rs`, `fake-acp/src/native_plugins.rs`, `docs/backend/specs/2026-12-13-native-extensions.md`
- Test: `shadows/tests/native_extension_flow.rs` (new), `shadows/tests/{mcp_tools,design_sessions,independent_design}.rs`

**Interfaces:**
- Consumes: B1–B8 public HTTP methods, harness setup and existing role-bound MCP tool checks.
- Produces: Test fixture `async fn run_pair(planner: NativeCli, designer: NativeCli) -> PairEvidence` plus a dated evidence matrix of actual adapter outcomes.

- [ ] **1. Write `crossed_sessions_never_share_authority`** in the named test target. Create different planner and designer CLIs in both orders, same-CLI pairs, a linked and a standalone designer. Change project on one, revoke and reopen, preserve history. First use a deliberately overbroad fake inventory to prove the test detects leakage.

```rust
assert_eq!(linked.preference_ids, direct.preference_ids);
assert_ne!(linked.thread, direct.thread);
assert!(!direct.can_call("design_session_report"));
assert!(!linked.can_call("design_target_suggest"));
assert!(!planner.can_call("mockup_save"));
```

- [ ] **2. Prove red.** Run `cargo test -p shadows --test native_extension_flow`. Expect the overbroad fixture violates isolation.
- [ ] **3.** Retain the bad fixture as a rejection case. Run the normal fixture end to end from discovery through confirmation, selection, opening, blocked sibling calls, stale update, unassign and removal. Verify the AYLUL list, project files and existing library bytes are unchanged. Include an authenticated standalone designer that tries the linked-only report and the reverse suggestion call. Assert both denials through the actual MCP entry point. Run `cargo test -p shadows --test native_catalog --test native_inventory --test native_changes --test native_codex_changes --test native_access --test mcp_tools --test design_sessions --test independent_design`.
- [ ] **4.** For each available approved provider profile, capture version, profile class, actual discovery result, installation, role/CLI/entry path, attempted action, observed tool set and opt-out after a fresh opening. Use disposable trusted fixtures and redact output. Record unsupported or unrun cases explicitly. Never promote an untested row or claim provider acceptance on the strength of the fixture.
- [ ] **5. Verify.** Rerun `cargo test -p shadows --test native_extension_flow`. Expect four pairings verified by automation, missing live evidence stated separately. Apply the plan's verification protocol.
- [ ] **6. Commit.** `git commit -m "test(extensions): prove project access across independent and linked sessions"`

### Task B10: Group the Claude catalog by who publishes it

**Needs:** B1. Approved by Mohammed on 2026-12-14 with the mockup [`catalog-sections.html`](../../frontend/specs/2026-12-13-native-extensions/catalog-sections.html). Real data on 2026-12-14: Claude Code lists 311 items in `claude-plugins-official` (306 carry `installCount`) and 4,965 in `anthropic-plugin-directory` (no `installCount`; each `source.url` names its GitHub repository). Other marketplaces appear only through installed items.

**Files:**
- Modify: Native + HTTP, `core-extensions/src/{native_catalog,claude_catalog,codex_catalog}.rs`, `docs/shared/requests/2026-12-13-native-extensions.md`, `docs/backend/specs/2026-12-13-native-extensions.md`
- Test: `shadows/tests/native_catalog.rs`, `fake-acp/src/native_plugins.rs` (fixture rows with and without `installCount`, three marketplaces)

**Interfaces:**
- `NativeItem` gains `install_count: Option<u64>` (the CLI's `installCount`, never computed) and `publisher: Option<String>` (the GitHub owner parsed from `source.url` or `source.repo`, plain text; none when the source is not GitHub).
- New `NativeSource = official | directory | local`, decided in one Extensions method from the marketplace name: Claude `claude-plugins-official` is `official`, `anthropic-plugin-directory` is `directory`, every other marketplace is `local`. Codex: `openai-curated-remote` is `official`, every other is `local`.
- `NativePage` gains `marketplaces: Vec<NativeMarketplace { name, source: NativeSource, available: usize, installed: usize }>`, counted over the whole snapshot (not the page), including marketplaces known only from installed items. Sorted official, directory, local, then by name.
- `NativeFilter` gains `marketplace: Option<String>` (exact name) and `order: Option<NativeOrder>` with `name` (default, today's order) and `installs` (by `install_count` descending, items without a count after, then by name). The cursor binds both.

- [ ] **1.** Write `catalog_groups_by_publisher_and_orders_by_installs` in `native_catalog.rs`: the three-marketplace fixture yields the three sources with whole-snapshot counts; `marketplace=claude-plugins-official&order=installs` pages by installs; a directory row carries its `publisher`; a cursor reused with another `order` or `marketplace` is refused as today's cursor rules require.
- [ ] **2.** Implement, regenerate `api/openapi.json` with the HTTP protocol, update the shared request and the owner spec's Profiles and operations, and the contracts.
- [ ] **3. Commit.** `git commit -m "feat(extensions): group the native catalog by publisher and order by installs"`

### Task B11: Probe what each real agent sees with a granted plugin

**Needs:** B7–B9. Mohammed, 2026-12-15: in the real app every access row is blocked, so no grant can be tried. Rows open only where a live run shows the agent sees what it was given and nothing else. Evidence only: no product code in this task.

Today on testing11 (2026-12-15): the Claude Planner listed no skills; the Codex Planner listed the person's 38 own skills from `HOME` (kept as is, [future.md](../../core/future.md) "Codex sessions see the person's own skills"); the Claude designer reads user, project and local settings and holds the `Skill` tool with no list, so it sees every enabled user plugin. A direct `claude -p --setting-sources ""` run still loads Claude Code's own `builtin` plugins (their skill `plugin-authoring` was listed); they are part of the program and outside access.

**Files:**
- Create: `docs/evidence/2026-12-15-native-access-probe.md` (use the actual run date)
- Scratch only, deleted after: a throwaway plugin in a marketplace of its own with two skills (`probe-a`, `probe-b`), one MCP server and one marker hook; a second plugin with one skill (`probe-other`)

- [ ] **1. Claude Planner.** Open a real Claude Planner the way `Setups::for_opening` does (settingSources `[]`, strict MCP, the Planner tools, the copied skill folder, the session `skills` list) with both skills of the probe plugin delivered. Ask it for its skill list and to call each probe skill and `probe-other`. Record what it sees and can call, whether the hook ran and whether the server started.
- [ ] **2. Claude designer through its agent file.** Write `skills: [probe:probe-a, probe:probe-b]` into a disposable copy of the managed `ui-ux.md`, open it the way the designer opens (`agent: ui-ux`, user/project/local sources) with the session `tools` **without** `Skill`. Record: are both skills preloaded when the agent runs as the main thread (not a subagent); can it reach `probe-other` or any other user plugin skill; which MCP tools and hooks from user plugins are present. If the main-thread agent does not preload `skills`, stop here and report: B12's designer route then needs another design.
- [ ] **3. Codex Planner and designer.** With the probe plugin installed in the dedicated home, open both roles with the B8 inline `plugins` table enabling the probe plugin and **no** `skills.config` entries. Record both skills visible, `probe-other` absent, the server disabled. Repeat with `probe-b` disabled in `skills.config`, and on both Claude routes with `probe-b` left out: only `probe-a` visible.
- [ ] **4.** Write the evidence: CLI versions, exact launch options, what each role saw and could call, and for each of the four rows (Claude/Codex × Planner/designer) one verdict: isolated, or what leaked. The person's own `HOME` skills on Codex are recorded, not counted as a failure (Mohammed's ruling above). Remove the probe plugins with the CLIs.
- [ ] **5. Commit.** `git commit -m "docs(evidence): what each native agent sees with a granted plugin"`

### Task B12: Grant a whole plugin, delivered per role and CLI

**Needs:** B11 evidence. Mohammed, 2026-12-15: access is granted per plugin, and a granted plugin gives the agent all its skills. The Planner keeps its route (a session skill list). B11 showed an agent file's `skills:` is not preloaded for a main-thread agent, and that the Claude designer reading user settings loads every user plugin and runs its hooks; on the Planner route with `settingSources: ["project"]` it is isolated and its `ui-ux.md` still loads (evidence finding 5). So the Claude designer takes the Planner route; `ui-ux.md` is not edited.

**Files:**
- Create: `core-db/migrations/0099_native_access_skills_off.sql` (the skills turned off inside a granted plugin, owner `extensions`)
- Modify: Native + HTTP + DB, `core-extensions/src/{native_access,native_opening,native_policy,model}.rs`, `core-extensions/src/store/native_access.rs`, `core-extensions/contract.yaml`; Harness, `core-harness/src/setup.rs`, `core-harness/contract.yaml`; `docs/backend/specs/2026-12-13-native-extensions.md`, `docs/shared/requests/2026-12-13-native-extensions.md`, `api/openapi.json`
- Test: `shadows-core/tests/{native_claude,native_codex}.rs`, `shadows/tests/{native_access,project_agent_setup,design_sessions,planner_switches}.rs`

**Interfaces:**
- The access list returns installed plugins first (`NativeKind::Plugin`, not builtin), each with its skills, then skills that belong to no plugin. Mohammed, 2026-12-15 (refined with Claude Desktop's plugin page): granting a plugin turns all its skills on; inside it the person can turn any single skill off. Saved: the plugin decision plus the skills turned off. A skill with no plugin is granted alone. A saved decision Core can no longer place stays revocable (spec, "Revocation independent of discovery").
- `NativeOpening` names granted plugins and, per plugin, the skills it holds at the verified revision minus those turned off. A plugin update that changes its skills needs fresh approval as today; a new skill in an approved plugin arrives off.
- The Claude designer opens with `settingSources: ["project"]` (no user or local settings), `strictMcpConfig`, its tools Read, Grep, Glob and Skill, the copied skill folder and the session `skills` list, as the Planner does. A designer with no grants opens the same way with an empty list.

- [ ] **1. Write the tests first.** `plugin_grant_delivers_every_skill_and_nothing_else` (both Claude routes and Codex, on the fixture: granted plugin's two skills present, sibling plugin absent, its server off); `skill_turned_off_inside_a_granted_plugin_is_absent`; `claude_designer_reads_no_user_settings` (setting sources are project only, a user plugin's skill is absent, `ui-ux.md` is unchanged); `skill_level_decision_stays_revocable`. Prove red.
- [ ] **2. Core.** In Extensions, grant and deliver per plugin. Claude Planner: copy every verified `SKILL.md` of the granted plugin into the content-addressed folder and list each in the session `skills`. Codex (both roles): enable the granted plugin in the inline `plugins` table and disable only its turned-off skills through `skills.config` (B8's route); its servers stay disabled. Claude designer: the same copied folder and session `skills` list as the Planner, with the setting sources above.
- [ ] **3. Spec.** Amend "Baseline and proof" (the Claude designer reads project settings only; its ambient user plugins no longer load) and "Effective access" (whole-plugin grants: a plugin's skills are delivered; its servers and hooks follow B11's verdict per row). Update the shared request and contracts; regenerate `api/openapi.json`.
- [ ] **4. Commit.** `git commit -m "feat(extensions): grant whole plugins and isolate the Claude designer"`

### Task B13: Open the rows the probe proved

**Needs:** B11, B12.

**Files:**
- Modify: `core-extensions/src/native_policy.rs`, `core-extensions/contract.yaml`, `docs/backend/specs/2026-12-13-native-extensions.md` (close the matching rows of the OPEN native capability matrix)
- Test: `shadows/tests/native_access.rs`

- [ ] **1.** Write `only_proved_rows_are_grantable`: each row B11 judged isolated is `agent` scope outside the fixture; every other row stays blocked with B11's reason instead of "has not been verified".
- [ ] **2.** Change `NativePolicy` to read the proved rows (role × CLI) from one table beside it, each row naming its evidence file. Project and local installs stay provider-managed as today.
- [ ] **3. Commit.** `git commit -m "feat(extensions): allow agent access where isolation was proved"`
- [ ] **4. Live check with Mohammed.** On testing11: grant a plugin to the Claude Planner, open a new conversation and see its skills; revoke, resume the same conversation and see them gone from the next opening.
