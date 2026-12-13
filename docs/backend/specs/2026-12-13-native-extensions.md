# Native extensions for project agents

**Proposed for engineering review, 2026-12-13.** The [approved experience](../../frontend/specs/2026-12-13-native-extensions/README.md) establishes where the person works. This document proposes the Core rules. Current [harness controls](../../core/specs/2026-09-24-harness-controls-design.md) and [local library](2026-10-21-settings-dialog-backend-design.md) remain authoritative until the corresponding amendments are approved.

## Native ownership

The person can browse each CLI's marketplace inside Shadows, inspect installed packages and their skills and MCP servers, install or remove a package through its CLI and grant a supported item to Planner or UI/UX Designer in a project. A direct designer and a linked designer share the project designer preference. Their conversations, scope and Shadows tools retain separate authority. Task executors and AYLUL profiles are outside this change.

| Owner | Responsibility |
|---|---|
| AppCore | Supply the configured executables and home identities once to the existing Extensions service, also used by Harness. |
| Extensions | Native discovery, evidence of support, mutation receipts, current access choices and effective session input. Keep the local AYLUL library separate. |
| Harness | Resolve the real project, role, CLI and opening type. Persist the verified native session digest and check it before reuse. |
| shadows-agent / shadows-process | Translate the effective setup to ACP or app-server, enforce pre-start controls and own subprocess lifetime respectively. |
| Grants | Existing role and origin checks for Shadows tools, unchanged by a package. |
| Instructions / Projects | Existing versioned instructions, project modes, links and Claude designer setup. |

Native package content, updates, plugin data, manifests and credentials stay in the provider profile. Persist only opaque identity, approval fingerprints, operation receipts and assignment decisions. Keep display metadata in bounded memory. Do not copy provider packages into AYLUL, planner-skills, a project or a second Shadows registry. Retain local imports, bundled skills, MCP write-only secrets and all existing settings. Reinstall, profile replacement and content changes never silently restore a prior grant.

## Baseline and proof

At `3363ed21`, `core-harness/src/setup.rs` builds the Planner from built-in instructions, standards and project text. The optional CLAUDE.md and existing project library switches are Claude-only. Its local skill bundle in `planner_skills.rs` is private to the conversation. Claude designer uses the managed `.claude/agents/ui-ux.md` and user/project/local settings sources. Codex designer uses its own prompt, starter skills, saved additions and selected library skills/MCP. Existing Planner and designer library commands refuse whole plugins.

The repository's `.claude/agents/frontend-builder.md` requests `frontend-design:frontend-design`. It is a development example. Never edit that file, a user's CLAUDE.md, or the installed UI/UX agent to persist preferences. A Claude skill preload is not an allowlist. Agent MCP declarations may add to inherited servers. Validate actual visibility and invocation in both directions. See [Claude subagents](https://code.claude.com/docs/en/sub-agents) and [installation scopes](https://code.claude.com/docs/en/plugins/install).

The local Claude Code 2.1.332 listing reported 15 installed entries and 4,492 available entries. A details query reported zero skills for an installed package whose skill file existed. Treat incomplete inventories as unknown. The local Codex CLI 0.177.3 exposes plugin list/add/remove with JSON. The available listing in the configured Shadows home stalled and was stopped. No successful Codex marketplace discovery, CLI mutation or per-agent native isolation was demonstrated. These are observation points, not minimum versions or fixed counts. Verify each configured binary. Use the [CLI marketplace](https://developers.openai.com/codex/plugins/). The [Codex app-server plugin methods](https://developers.openai.com/codex/app-server/) were marked under development when reviewed. Do not make them a production dependency.

## Profiles and operations

1. Discover on explicit Extensions use. Claude uses the effective Claude user environment of the configured executable and a neutral working directory for global operations. Codex uses the configured executable and dedicated `CODEX_HOME` from StartConfig. Label both profiles. Never fall back to the interactive Codex Desktop home, a project's own executable or an AYLUL agent home. A project/local Claude installation is read-only here. If native listing depends on a project, read that context separately only when selected. Never mutate a project implicitly.
2. Use typed argument vectors through shadows-process, no shell, terminal input, model turn or CLI string from a page. Isolate discovery from grants, provider keys unrelated to the CLI and project environment overrides. Treat plugin text as plain data. Never run a discovered hook, server or plugin to populate details. Surface a bounded error when discovery needs authentication, prompts, an unsupported format or a newer CLI.
3. Proposed bounds per provider: 15 seconds for reads, 90 seconds for writes, 16 MiB stdout, 64 KiB stderr, 60 seconds in-memory freshness, 40 items by default and at most 100 per page. Drain both streams concurrently, terminate and reap on limit or timeout. An incomplete response never implies zero installed items. Keep installed discovery available independently of marketplace discovery. Coalesce identical reads. A stalled provider must not block the other provider, conversations or a database writer.
4. Use a stable item identity over CLI, profile identity, marketplace, source identity, package, installation scope, kind and qualified component ID. Hash canonical tuples using the existing fingerprint facility. Revision binds version, verified content identity, component inventory and relevant policy. Namespace local and native IDs separately. For an unverifiable source or a changed scope, suppress mutating controls. A page token cannot select an executable, filesystem path, arbitrary argument, server configuration or credential.
5. Only the person can initiate a change through guarded HTTP. Show source, profile, exact scope, included components, automatic enablement, setup needs and uninstall consequences before confirmation. Recheck identity and revision just before spawning. Refuse ambiguous selectors and implicit repository changes. Never send blanket yes, force, prune or accept-command arguments. If consent or login needs the native client, report that requirement and preserve the pending choice. Observe updates from the provider on refresh. No updater or background installation in Shadows.
6. Serialise changes for the same profile. A durable command claim precedes process launch. Replaying it never launches a second process. Persist an observed result separately. A timeout, lost local response, process crash or contradictory read leaves an uncertain outcome until reconciliation. Block another change of the same package until resolved. Reconciliation only observes current state. Record a present or absent observation without attributing an external person's action to Shadows. Keep uncertain results when observation is inconclusive. Always let the person refresh.
7. Preserve the existing daemon origin guard and command identity conventions. No agent-facing install, access or removal tool. Reject installation where native auto-enablement could affect a managed session outside its policy. Provider scope may affect ordinary CLI sessions outside Shadows. Show that impact explicitly. A provider with no safe installation path retains browsing and a native setup explanation.

## Effective access

| Core state | User action | Required runtime evidence |
|---|---|---|
| `agent` | Save explicit choices for a project, CLI, item and supported roles. | Verified opt-in is available, opt-out and other roles lack it, no sibling activation. |
| `provider` | Show Managed by Claude Code or Managed by Codex. | Scope is provider-wide. Show whether managed sessions exclude or inherit it. |
| `built_in` | Inspect defaults in place. | Existing role defaults remain immutable here. |
| `blocked` | Show the reason and a recovery path. | Unsupported, unverified, unavailable, incomplete inventory, missing dependency or stale approval. |

Support is a property of the entire launch, including plugin hooks, commands, agents, nested servers, companion skills and inherited settings. Approve a whole plugin only when its entire execution footprint can be enforced. Approving a child must not activate siblings. Show required parent relationships and reject conflicting decisions. Never infer capability from installation success or a settings checkbox. For credentials use existing provider setup or existing MCP secret forms. Never return raw environment, bearer, local executable paths or CLI output.

Resolve a fresh effective selection at open, resume, reconnect and fork. Use explicit inputs before any plugin may run. Retain the current Codex isolation (including disabled plugins, apps, hooks and untrusted root) unless a reviewed amendment and a real provider test establish narrower explicit exposure. A safe independent skill may be delivered through a verified provider-owned reference. Do not emulate a plugin by pasting instructions. Keep the exact Shadows server, restricted tools and grant lifecycle. If ambient configuration cannot be controlled, report the real scope or block the opening. A failed verification never broadens access. Reject stale selected entries with an actionable reason. When no new assignments exist, a marketplace outage alone cannot block a normal session.

### Durable native session authority

Access changes affect the next native opening. A live session or stored transcript can retain previous context. Do not promise immediate withdrawal from a running process. A provider update that changes execution contents requires fresh approval before any affected managed launch.

Harness records a versioned fingerprint of the actual verified native extension inputs for each managed project session, including an explicitly empty selection. Keep it independent of today's assignments and of the context-text digest. Bind the record to the thread, provider session ID, project, CLI and profile. Include role, origin, relevant policy version and canonical effective component identities, generations and approved revisions in the fingerprint. Exclude rotating grants, credentials, unrelated project edits and display text.

On restart, reconnect, resume and the first native opening of an eligible Planner fork, compare the exact prior session record with the current verified inputs before using the old native ID. The fork reads its pinned source thread and session pair. Its own successful opening gets a separate record. Revoking the final assignment changes the effective set to empty and must still trigger comparison. Never infer prior authority from current grants, a missing row or an empty catalog.

Unknown, corrupt, incompatible or mismatched records require a fresh conversation unless the adapter proves that all prior extension authority is discarded before any plugin can run. Keep history and source IDs intact. Explain the required action and do not open a replacement silently. A genuine new session with no selections can still start offline. Store successful evidence before exposing the session. Failed verification or persistence closes the attempted opening and revokes its grant.

### Revocation independent of discovery

Extensions returns saved references for the selected project, CLI and profile even when discovery is incomplete, the package disappeared or a new version has replaced it. An explicit revoke removes only the exact stored decision. It uses the saved revision, requires no provider call and never uninstalls anything. All new grants still require current verified inventory. No partial commits of mixed edits. Keep the opening fingerprints after revocation so a stale native session cannot inherit its former permissions.

**OPEN — native capability matrix.** Close one row per provider, version, role and item kind with a controlled positive and negative launch trace, including an unselected sibling and an updated version. Until then the row stays blocked. Preserve browsing, existing managed switches and independent delivery of supported rows. Decisions that change existing harness policy belong in the harness controls spec before corresponding activation ships.
