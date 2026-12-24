# Backend agents

Who does what on the backend side: **Hamoud** (the lead) and the two agents he runs,
`backend-builder` and `backend-fixer`. The project rules, including the ones on tests and
paperwork, are in [`CLAUDE.md`](../../CLAUDE.md). The frontend has its own file,
[`docs/frontend/AGENTS.md`](../frontend/AGENTS.md).

This side is `crates/`, `api/openapi.json`, `docs/backend/` and `docs/codebase/`. The web
client is Masada's side.

## Where things are

1. `crates/shadows-core/src/app.rs`: every service and its crate. Start there.
2. `crates/core-<service>/contract.yaml`: background on that service. Search it for what you
   need; do not read a long one whole.
3. [`docs/backend/stages.md`](./stages.md): where the work is now, and the next task. A plan's
   tasks enter it after Mohammed approves the plan.
4. `docs/backend/specs/` and `docs/backend/plans/`: decisions, and the plan of each large piece.

## The roles

- **Hamoud** plans with the user, keeps `stages.md`, runs the builder and the fixer, and
  reports to the user in Arabic, short.
- **backend-builder** builds the task it is given.
- **backend-fixer** finds the root cause of one failure and fixes it.

## A task in `stages.md`

```markdown
### B-3 · <one-line goal>
- Status: todo | doing | done | blocked
- Plan: docs/backend/plans/<file>.md#<section>   (when there is one)
- Start at: <the files or service the work begins in>
- Done when: <what a person or a test can see>
```

`stages.md` holds only what is left: a done task leaves it when its PR merges.

## Working on a task

1. Read the task, then the code it starts at. `Start at:` (or `Touch:` in an older task) is
   where to look first, not a fence: change what the goal needs, and name anything
   surprising in the report. Stop and ask only when the work needs a decision that is
   Mohammed's: a new service, a new route family, or a change to what was approved.
2. A changed route or served type changes what the web sees. Regenerate the document
   (`UPDATE_OPENAPI=1 cargo test -p shadows --test all openapi::`) and tell Masada in the report.
3. Run the tests your change touches, `cargo fmt --all --check`, and clippy for the crates
   you changed. The full checks run once, before the PR.
4. Commit your own files by name: another builder may be committing to the same branch.
5. Set the task's status and report: what changed, what ran, what is left.

## Shared requests

A large change to the API that both sides must agree on is written in
`docs/shared/requests/` ([`docs/shared/README.md`](../shared/README.md)). A small one needs
only a message.
