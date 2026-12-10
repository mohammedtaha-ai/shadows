# Project Executions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans for inline execution or superpowers:subagent-driven-development if Mohammed explicitly chooses delegation. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Supply one compact read of project attempts for the conversation's Executors tab.

**Architecture:** `AppCore::runs()` delegates to Runs. Runs lists attempts through its private store and resolves titles through the owning Plans service for each distinct recorded workflow version. The HTTP handler passes through the typed result.

**Tech Stack:** Rust, SQLx/SQLite, Axum and Utoipa.

**Spec:** [Shared request](../../shared/requests/2026-12-10-project-executions.md) and [frontend interaction](../../frontend/plans/2026-12-10-resizable-conversation-side-panel.md#interaction-spec).

**Status:** Approved for inline implementation on 2026-12-10. B-291 is in [stages](../stages.md).

## Global Constraints

- Return every running attempt followed by at most 20 ended attempts, with deterministically newest starts first within each group.
- Read only the chosen project's attempt summaries. Use the existing attempt ID and thread ID. Attempt history includes archived and superseded workflow versions because they may have recorded work.
- Respect AppCore ownership. Runs queries its own table only. Projects validates the project and Plans resolves titles. The route makes one service call.
- Keep the data read-only. Existing project events and executor thread reads supply refresh and activity.
- Generate the OpenAPI snapshot from source. Keep the existing single build cache.

## Review Focus

1. A project with parallel running attempts and over 20 ended attempts receives every running item and exactly its 20 newest ended items.
2. Attempts in another project and a removed project stay outside the result.
3. Older frozen versions retain their historic plan and task titles after a newer version is made.
4. Same-time items have a stable ID tie-break, and a missing historic title leaves the attempt inspectable by ID.
5. The route serves summaries even when stored reports are long, and generates a response schema with no report or transcript field.

---

### Task 1 · Serve the project execution summary

**Files**

- Modify `crates/core-runs/src/lib.rs`, `src/model.rs`, `src/store/mod.rs` and `crates/core-runs/contract.yaml`.
- Modify `crates/shadows-core/src/lib.rs` to re-export the response type.
- Modify `crates/shadows-http/src/runs.rs`, `src/routes/core.rs`, `src/contract.yaml` and `api/openapi.json` (generated).
- Extend `crates/shadows/tests/runs_routes.rs` and the existing integration target `crates/shadows-core/tests/runs_attempts.rs`. Put project summary scenarios in `crates/shadows-core/tests/runs_attempts/project_executions.rs`. Update `docs/codebase/README.md` for ownership of the new route or module.

**Interfaces**

- `Runs::project_executions(&self, project: &ProjectId) -> Result<Vec<ProjectExecution>, RunsError>`.
- `RunsStore::project_executions(&self, project: &ProjectId) -> Result<Vec<ProjectExecution>, RunsError>`. Store rows carry the recorded attempt fields. Runs fills the optional titles from Plans.
- `ProjectExecution` fields and HTTP errors follow the shared request. Reuse typed IDs and `AttemptState`, plus `Serialize` and `ToSchema` as for the other Runs reads.
- `GET /api/projects/{id}/executions` mounts in `routes::core::runs`. The handler takes `Path<ProjectId>` and calls `s.core.runs().project_executions(&id)`.

- [ ] **Extend the existing route harness.** Check an existing project's empty response and unknown ID, then deserialize an actual populated response. Exercise the service with the existing attempt fixtures in the current `runs_attempts` integration target.

  ```rust
  assert_eq!(empty_status, 200);
  assert_eq!(empty_body, json!([]));
  assert_eq!(missing_project_status, 404);
  assert_eq!(row["thread_id"], json!(attempt.thread_id));
  assert!(row.get("report").is_none());
  assert!(row.get("transcript").is_none());
  assert_eq!(list.iter().filter(|row| row.state == AttemptState::Running).count(), 2);
  assert_eq!(list.iter().filter(|row| row.state != AttemptState::Running).count(), 20);
  assert!(list.iter().all(|row| row.id != other_project_attempt.id));
  assert_eq!(historic_row.task_title.as_deref(), Some("Original task title"));
  ```

  Use the fixtures' public operations for normal lifecycle coverage. Seed 21 ended attempts, including the earliest starter finishing last. Assert all 20 expected IDs in newest-start order and the exclusion of the earliest starter. A fixture that needs exact timestamps or an orphaned title can seed that state inside the Runs store's private test boundary. Assert descending IDs among equal starts, running before ended, and `None` with preserved `thread_id` for a missing historic title.
- [ ] **Run the red route test.** `cargo test --locked -p shadows --test runs_routes project_executions` fails at the missing endpoint.
- [ ] **Implement and document the read.** Validate the project through `Projects::get`. Select only the shared request's recorded columns from `run_attempts`, with the project predicate on both the running and recent-ended groups, and a SQL limit of 20 on the ended group. Read both groups in one SQL snapshot. Order starts using parsed timestamps with a stable attempt ID tie-break. Resolve labels once per unique workflow ID in the service through its existing plan read. A missing version or task produces a null label. Propagate actual storage failures. Limit this task to the Runs service, the thin adapter and generated contract. Verify the existing project index serves the predicate before considering a migration.
- [ ] **Regenerate OpenAPI.** In PowerShell from the root, run `$env:UPDATE_OPENAPI='1'` and then `cargo test --locked -p shadows --test openapi`. Unset `Env:UPDATE_OPENAPI` before verifying the committed snapshot. Inspect the snapshot diff for the new route and projected schema.
- [ ] **Run the green checks.** Run `cargo test --locked -p shadows-core --test runs_attempts project_executions`, `cargo test --locked -p shadows --test runs_routes --test openapi --test codemap` and `cargo fmt --all --check`. Commit the scoped changes with `feat(runs): list project execution summaries`.
