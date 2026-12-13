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
4. Keep exact revocation available offline. After revoking the last assignment, neither a restart nor a fork may restore the former capabilities. B6–B8.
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

**Needs:** B6 and approval of the Claude runtime amendment

**Files:**
- Create: `core-extensions/src/native_opening.rs`, `core-db/migrations/0099_native_session_access.sql`, `core-harness/src/store/native_session_access.rs`, `shadows-core/tests/{native_claude,native_session_access}.rs`
- Modify: Runtime + DB, `core-harness/src/store/mod.rs`, `core-extensions/src/{lib,native_access,model}.rs`, `shadows-core/src/lib.rs`, `shadows-agent/src/{claude,acp/session,acp_tests}.rs`, `shadows/tests/{planner_switches,design_sessions}.rs`
- Test: `shadows-core/tests/{native_claude,native_session_access}.rs` (new), `shadows/tests/planner_switches.rs`, `shadows-agent/src/acp_tests.rs`, DB tests

**Interfaces:**
- Consumes: B6 pinned decisions, `Setups::for_opening`, `Setups::for_designer`, `SessionSetup`, existing managed agent installation check and Grants.
- Produces: `async Extensions::native_opening(&self, project: &ProjectId, cli: NativeCli, role: NativeRole) -> Result<NativeOpening, ExtensionsError>`. `NativeOpening` contains verified provider references, skill selectors, MCP specs and a revision digest. Keep operational fields out of serialization and Debug.
- Harness owns `NativeSessionKey { thread: ThreadId, session_id: String, project: ProjectId, cli: NativeCli, profile_id: String }`. Private async `HarnessStore::opening_digest(&self, key: &NativeSessionKey) -> Result<Option<String>, StorageError>` reads the prior record. Private async `HarnessStore::record_opening_in(tx: &mut Tx, key: &NativeSessionKey, digest: &str) -> Result<(), StorageError>` writes it. Use the same comparison in B8.
- `Extensions::check_opening_in(tx: &mut Tx, opening: &NativeOpening) -> Result<(), ExtensionsError>` is async. Check the same project's role-specific selection and package generations against the opening snapshot using the Extensions store. Include `core-extensions/src/store/native_access.rs` in B7. No CLI calls inside this method.

- [ ] **1. Write `claude_preload_does_not_authorize_siblings`** in the named test target. Use a synthetic package with two skills, a server and a marker hook. Select only one skill, then inspect the actual setup and spawned invocation.

```rust
assert_eq!(visible, ["fixture:layout"]);
assert!(!other_role.can_call("fixture:layout"));
assert_eq!(fixture.hook_starts(), 0);
assert!(!fixture.project_agent_changed());
```

- [ ] **1a. Write `last_revoke_survives_restart_and_first_fork_open`** in native_session_access.rs. Approve a Planner skill, complete a native turn and create an unopened eligible fork. Revoke the only assignment, close and reconstruct Core over the same database. With a fixture that retains old authority, attempt both resume and first fork opening. Separately cover an unchanged empty selection offline, missing legacy baseline, bad digest version, failed persistence, source removal, and a successful fork followed by its own resume.

```rust
assert!(resume_requires_new_session && fork_requires_new_session);
assert_eq!(adapter.old_session_starts(), 0);
assert_eq!(history_after, history_before);
assert_eq!(grants_after_failed_open, 0);
assert!(unchanged_empty_resumed_offline);
assert_ne!(child_session_id, source_session_id);
```

- [ ] **2. Prove red.** Run `cargo test -p shadows-core --test native_session_access --test native_claude --test planner_isolation`. Expect the missing durable comparison to allow a stale resume or fork.
- [ ] **3.** Resolve live selections for the stored role before issuing a grant. Skip marketplace discovery for an empty selection, never the prior-session comparison. Revalidate installation identity, dependency closure and content before every open, resume and fork. Build an immutable provider reference from safe verified paths only. Fail closed if a mutable reference could be swapped before use.
- [ ] **3a.** Add Harness-owned `native_session_access` in migration 0099. Key by the exact NativeSessionKey, with digest schema version and digest. Update DB pins to 98 entries at this baseline. Never backfill approvals from current assignments. Store a fingerprint of verified components sorted by key, installation generations, approved revisions, role, design origin and relevant policy version. Hash the empty set too. Exclude expiring grant credentials, thread-specific secrets, timestamps and unrelated access revisions. No data from the invocation text digest.
- [ ] **3b.** In `Sessions::open_selected` resolve the check immediately after `SessionStart` selection, before spawning the fresh adapter or issuing a grant. For Resume use the exact thread and recorded native ID. For the first Planner Fork use `Threads::get_in` on the child for `forked_from_thread` and the pinned `TurnContext.fork_session_id`. Never look up the parent's latest ID. Once the child owns a session, compare its own pair. Preserve the designer fork refusal. Limit the guard to ordinary project Planner and designer sessions.
- [ ] **3c.** Missing, unreadable, unsupported or mismatched prior evidence prevents reuse. Return an actionable `OpenError::Start` requesting a new conversation without touching history, unless isolated adapter tests prove prior authority is cleared before execution. Never silently retry as New. Unchanged verified empty sessions can resume without network. Unrelated access edits and normal grant rotation leave the digest unchanged.
- [ ] **4.** Merge explicitly verified Claude plugin references, qualified skills and MCP names into session setup alongside existing local switches. Deny collisions with `shadows` or duplicate provider/local tool names. Check the pinned ACP options and effective settings sources for both paths. Do not rewrite the user agent markdown, pass through all user plugins, or use a prompt as enforcement. Preserve Planner CLAUDE.md semantics and Claude designer setup recovery.
- [ ] **5.** Exercise ambient plugin hooks, unselected sibling invocation and disabled skills on an isolated real adapter as well as fake ACP. If no isolated route exists, implement and test the blocked or provider-wide branch for that row. Record why in native_policy and the owner spec. Distinguish a verified individual reference from a package-wide switch. No unverified row is grantable.
- [ ] **6.** After successful setup and before publishing `Live`, use one short write for `Extensions::check_opening_in` and `HarnessStore::record_opening_in` on the returned session ID. Reject changed selections and mismatched resume IDs. Identical records are idempotent. Never overwrite conflicting records or replace the source record on fork. On persistence or verification failure use the existing forget, revoke and stop path. Preserve Threads' first-session-ID write in Turns. Retain prior evidence across close, restart and last revocation. Do not hold a writer during adapter work. Test a revocation committed while setup was paused and assert no usable session escapes.
- [ ] **6a.** Run `cargo test -p shadows-core --test native_session_access` and the DB checks. Verify the pre-0099 database upgrades without inventing a digest and no stale native ID is reused. Also run `cargo test -p shadows --test planner_switches --test design_sessions` and `cargo test -p shadows-agent --lib`.
- [ ] **7. Verify.** Rerun `cargo test -p shadows-core --test native_claude --test planner_isolation`. Expect selected-only visibility on verified paths and explicit refusal on every unsupported path. Apply the plan's verification protocol.
- [ ] **8. Commit.** `git commit -m "feat(harness): resolve scoped Claude extension inputs before launch"`

### Task B8: Verify Codex role isolation in the managed home

**Needs:** B7 shared opening interface and approval of any Codex policy amendment

**Files:**
- Create: `shadows-core/tests/native_codex.rs`
- Modify: Runtime, `core-extensions/src/{native_opening,codex_catalog}.rs`, `shadows-agent/src/{codex,codex/session,codex/connection}.rs`, `shadows-agent/tests/codex.rs`
- Test: `shadows-core/tests/native_codex.rs` (new), `shadows-core/tests/{codex_session,native_session_access}.rs`, `shadows-agent/tests/codex.rs`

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

- [ ] **1a.** Run the B7 restart matrix for Codex with a reused native ID in a different profile. Assert `assert_eq!(other_profile_resume_calls, 0)` and verify unchanged scope still permits normal token rotation.
- [ ] **2. Prove red.** Run `cargo test -p shadows-core --test native_codex --test codex_session --test native_session_access`. Expect missing profile-specific effective inputs or unhandled changed approval.
- [ ] **3.** Keep grantless catalog launch isolated. Apply only verified session-local inputs to the authenticated process before it starts. Preserve the dedicated home, exact Shadows server, approval controls, shell exclusions, disabled hooks, sandbox and untrusted project. Existing explicit designer MCP and built-ins must still work. No broad `features.plugins=true` fallback.
- [ ] **4.** Test provider native skill, plugin and MCP separately for Planner and designer. Reject any path requiring blanket enablement, a copied package, stale sibling approval or extra provider startup effects. In those cases return a precise blocked reason and no writable switch. Verify advertised and callable tools after startup, closing on mismatch. No opening should require marketplace network access.
- [ ] **5.** Probe a changed version, registry removal, resume, fork, different home and absent CLI. Record positive/negative adapter evidence per supported row or keep it unavailable. Run `cargo test -p shadows-agent --test codex` plus `cargo test -p shadows --test designer_code --test independent_design`.
- [ ] **6. Verify.** Rerun `cargo test -p shadows-core --test native_codex --test codex_session --test native_session_access`. Expect pre-launch isolation, unchanged default launches and no authority on a replaced installation. Apply the plan's verification protocol.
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
