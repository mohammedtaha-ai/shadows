# Native Extensions and project agent settings

- **Accepted by Mohammed on 2026-12-13.** Native controls require the runtime evidence below.
- [Approved Extensions mockup and visual rules](../../frontend/specs/2026-12-13-native-extensions/README.md) · [Core policy](../../backend/specs/2026-12-13-native-extensions.md)
- Backend plan `docs/backend/plans/2026-12-13-native-extensions.md` at `ec9a1dbe` · Frontend plan `docs/frontend/plans/2026-12-13-native-extensions.md` at `ec9a1dbe`

## Need

Browse the actual catalog supplied by the selected CLI inside Shadows. Native installation, maintenance and updates belong to that CLI. Use the one Agent access detail from either entry point. Select a project and grant a capability to Planner or UI/UX Designer where enforceable. Open the same market from the agent and return to that exact project, role and CLI. Retain managed local items on their current paths. An unavailable CLI leaves the other CLI usable.

## Wire agreement

All paths below use `/api`. Use the existing OpenAPI transport, error envelope, ProjectId and string command IDs. JSON names are snake_case. No CLI commands, access tokens, secret inputs, arbitrary URLs or filesystem locations in these requests. The following model names are proposed additions.

| Operation | Input | Result |
|---|---|---|
| GET `/extensions/native/{cli}` | `NativeFilter` query | `NativePage` |
| GET `/extensions/native/{cli}/items/{item}` | Opaque key in path | `NativeDetail` |
| POST `/extensions/native/{cli}/changes` | `NativeChange` | `NativeReceipt` |
| GET `/extensions/native/{cli}/changes/{command_id}` | Existing command identity | `NativeReceipt` without provider mutation |
| POST `/extensions/native/{cli}/changes/{command_id}/reconcile` | `{command_id: string}` for this distinct reconciliation | `NativeReceipt` for original change |
| GET `/projects/{id}/native-access/{cli}` | Explicit live project and CLI | `NativeAccess` |
| PUT `/projects/{id}/native-access/{cli}` | `AccessEdit` | `AccessSaved`, then refresh the GET |

`cli` is `codex` or `claude-code`. Use these proposed value shapes when registering Rust schemas and generating web types. A field marked `?` may be omitted. Square brackets denote lists.

```text
NativeFilter = {tab: marketplace|installed|skills|mcp, q?:string, cursor?:string,
                limit?:integer, refresh?:boolean, marketplace?:string, order?:name|installs}
NativeItem = {key:string, name:string, description:string, kind:plugin|skill|mcp,
              marketplace:string, parent_key?:string, version?:string, revision:string,
              installed:boolean, scope:user|project|local|profile|unknown,
              availability:ready|setup_required|unknown, reason?:string,
              install_count?:integer, publisher?:string}
NativeMarketplace = {name:string, source:official|directory|local|builtin, available:integer,
                     installed:integer}
                     // builtin (Claude Code's own `builtin` plugins) is never listed in
                     // `marketplaces`; its items stay in the Installed tab.
NativePage = {cli, profile_label:string, profile_id:string, snapshot:string,
              items:[NativeItem], marketplaces:[NativeMarketplace], next?:string, featured_key?:string, stale:boolean,
              status:ready|unavailable|timeout|unsupported|setup_required|invalid_output,
              reason?:string}
NativeDetail = {item:NativeItem, profile_id:string, profile_label:string,
                components:[NativeItem], inventory:complete|unknown,
                actions:[install|remove], impact:string, reason?:string}
NativeChange = {command_id:string, action:install|remove, item_key:string,
                expected_profile:string, expected_revision:string}
NativeReceipt = {command_id:string, cli, action:install|remove, item_key:string,
                 state:running|succeeded|failed|unknown|observed_present|observed_absent,
                 reason?:string}
NativeRule = {item:NativeItem, role:planner|ui_ux, scope:agent|provider|built_in|blocked,
              enabled:boolean, effective:included|excluded|unknown, reason?:string,
              applies:next_open|new_session|provider}
SavedGrant = {item_key:string, item_revision:string, role:planner|ui_ux, skills_off:string[]}
NativeAccess = {project_id:string, cli, profile_id:string, revision:integer,
                rules:[NativeRule], saved:[SavedGrant], complete:boolean, reason?:string}
AccessSaved = {project_id:string, cli, profile_id:string, revision:integer}
AccessEdit = {command_id:string, expected_profile:string, expected_revision:integer,
              changes:[{item_key:string, item_revision:string, role:planner|ui_ux,
                        enabled:boolean}]}
```

- The provider identity is opaque and stable across daemon restart for the same configured profile. Listing is global. The access read uses installed items and current saved decisions for this project, including unavailable previously selected items. Preserve unknown status even when the last snapshot is empty. A partial read disables new grants and carries a reason. Explicit revocation of a known assignment remains possible.
- `saved` is the complete set of enabled decisions in the same project/CLI/profile snapshot as `revision`. Return it even when `complete=false` or `rules=[]`. Each reference retains the approved revision. Never substitute a revision from a later listing or invent a NativeItem for an absent package. An unresolved profile cannot be replaced by a different profile.
- Grant a plugin to include its verified skills. Send a child skill with enabled false to exclude it and true to restore it. Revoking the parent clears its exclusions. Revoke an earlier revision before approving its replacement. A plugin child cannot be granted independently. Skills from a changed inventory require new approval.
- A revoke-only PUT uses `expected_profile` and `expected_revision` from NativeAccess. Copy only item_key, item_revision and role from SavedGrant and add `enabled:false`. After replay classification validate live project, CLI, profile, access revision, key, role and saved item revision in the writer. No online lookup or installer. Changed or missing decisions return 409 for a fresh command. Same-ID replay returns its original acknowledgement. Any enable in the batch requires full grant verification or the entire batch fails.
- Catalog search is case-insensitive over display name and description, trimmed and limited to 160 characters. Order by normalized name then key. A search orders by relevance first: exact name, then name prefix, then name contains, then description-only matches; within each group official before directory before local, then the chosen order. An installed plugin with no description of its own shows its installed manifest's `description`, since the CLI's available list leaves installed plugins out; none when the manifest has none. The cursor binds the provider, profile, snapshot, tab, search, marketplace, order and offset. `order=installs` sorts by the CLI's `install_count` descending, rows without one after, then by name. `marketplaces` counts the whole snapshot, not the page: `available` is every listed plugin, installed ones included. On expiry restart at page one. A fresh read bypasses only the in-memory cache. Installed counts must be authoritative or omitted. Feature only a row explicitly marked by the provider.
- The UI sends a nonempty delta of at most 100 unique item/role pairs. One command can change both roles for the same CLI, with one optimistic revision per project/CLI/profile. Sort by item and role before fingerprinting. All changes commit together. Keep submitted state distinct from observed session state. The last response of another tab may invalidate a draft but cannot overwrite it.
- The existing Claude Planner and Codex designer local skills/MCP stay on their own query and command paths. Project modes stay project-wide. Planner instructions have one project version across CLIs. Keep Claude designer setup distinct from editable Codex designer additions. A new native installation does not grant either role automatic access in Shadows.

## Errors and recovery

| Condition | HTTP or result | Screen |
|---|---|---|
| Missing provider, unsupported flag, sign-in, timeout or undecodable catalog | 200 with typed page status, no invented inventory | Explain the affected CLI. Offer explicit refresh and provider switch. |
| Invalid key format, invalid filter, duplicated delta, missing confirmation fields or prohibited scope | 422 via existing invalid-command mapping | Keep inputs and show the Core reason. |
| Missing or unavailable item detail | 404 or provider failure | Keep the selected key and project. Offer revoke-only for an exact saved match. Otherwise offer Retry or Back. |
| Removed project or missing receipt | 404 | Clear project actions without selecting another project. A missing receipt after a lost send is not proof that the action failed. |
| Stale review, profile, cursor or access revision | 409 revision conflict | Refresh, preserve the draft and require review of the new facts. |
| Same command ID, different normalized payload | 409 command conflict | Never retry it with changed data. |
| Provider accepted an operation but outcome is uncertain | 200 receipt with `running` or `unknown` | Show Check status. Reconcile explicitly without re-running the installer. |
| Native process cannot complete or content is blocked | Sanitized reason in receipt or rule | Keep currently installed or selected state visible. No silent success. |

## Work order and review

1. B1 → B2 → B3 establish bounded native discovery and detail. F1 can proceed independently, then F2 → F3 against published routes.
2. B4 → B5 and F4 deliver reviewed native operations. B6 defines project access. B7 and B8 prove provider-specific delivery. F5 uses the verified access contract.
3. F6 joins the routes and preserves return context. B9 and F7 exercise the integrated path with disposable evidence. Complete B9 before the final browser run.

Each plan defines its own tests and commit scope. Keep the single Extensions mockup and product specs after cleanup.
